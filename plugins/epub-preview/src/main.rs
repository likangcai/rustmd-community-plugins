// epub_preview 社区插件：将 EPUB 电子书渲染为自包含 HTML 只读预览。
// 契约 v2：stdin 读入单行 JSON 请求（render_preview），stdout 输出 JSON 行结果。
// 纯 Rust 实现（zip + base64），跨平台无外部依赖；产出 HTML 剥离脚本，
// 内容视为不可信，由宿主沙箱 iframe 展示。

use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    action: String,
    input: String,
    output_dir: String,
}

/// 读取 zip 内条目字节。
fn read_zip_entry<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    match archive.by_name(name) {
        Ok(mut f) => {
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).ok()?;
            Some(buf)
        }
        Err(_) => None,
    }
}

/// 从 XML 标签文本中提取属性表（key="value" / key='value'）。
fn parse_attrs(tag: &str) -> BTreeMap<String, String> {
    let mut attrs = BTreeMap::new();
    let bytes: Vec<char> = tag.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '=' && i + 1 < bytes.len() && (bytes[i + 1] == '"' || bytes[i + 1] == '\'') {
            let mut start = i;
            while start > 0 && !bytes[start - 1].is_whitespace() && bytes[start - 1] != '<' {
                start -= 1;
            }
            let key: String = bytes[start..i].iter().collect();
            let quote = bytes[i + 1];
            i += 2;
            let mut value = String::new();
            while i < bytes.len() && bytes[i] != quote {
                value.push(bytes[i]);
                i += 1;
            }
            attrs.entry(key.trim().to_string()).or_insert(value);
        } else {
            i += 1;
        }
    }
    attrs
}

/// 相对路径解析（OPF 所在目录 + href），处理 ./ 与 ../。
fn resolve_path(base_dir: &str, href: &str) -> String {
    let combined = format!("{}{}", base_dir, href);
    let mut parts: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop();
            continue;
        }
        parts.push(seg);
    }
    parts.join("/")
}

/// 剥离 <script> 块，避免不可信内容中的脚本经数据 URI 逃逸。
fn strip_scripts(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut out = String::new();
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("<script") {
        let start = pos + rel;
        out.push_str(&s[pos..start]);
        match lower[start..].find("</script>") {
            Some(end) => pos = start + end + "</script>".len(),
            None => break,
        }
    }
    out.push_str(&s[pos.min(s.len())..]);
    out
}

/// 提取 <body ...> 与 </body> 之间的内容。
fn extract_body(xhtml: &str) -> String {
    let lower = xhtml.to_lowercase();
    let start = match lower.find("<body") {
        Some(i) => match xhtml[i..].find('>') {
            Some(j) => i + j + 1,
            None => return xhtml.to_string(),
        },
        None => return xhtml.to_string(),
    };
    let end = lower[start..]
        .find("</body>")
        .map(|e| start + e)
        .unwrap_or(xhtml.len());
    xhtml[start..end].to_string()
}

/// 图片资源转 base64 data URI。
fn image_data_uri<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>, path: &str) -> Option<String> {
    let mime = match path.rsplit('.').next()? {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        _ => return None,
    };
    let bytes = read_zip_entry(archive, path)?;
    use base64::Engine;
    Some(format!("data:{};base64,{}", mime, base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// 内联文档中的图片引用（src="..."），无法解析的保持原样。
fn inline_images(html: &str, doc_dir: &str, archive: &mut zip::ZipArchive<std::fs::File>) -> String {
    let marker = "src=\"";
    let mut out = String::new();
    let mut pos = 0;
    while let Some(rel) = html[pos..].find(marker) {
        let start = pos + rel + marker.len();
        let end = match html[start..].find('"') {
            Some(e) => start + e,
            None => break,
        };
        let src = &html[start..end];
        out.push_str(&html[pos..start]);
        pos = end + 1;
        if src.starts_with("data:") || src.starts_with("http") {
            out.push_str(&html[start..end + 1]);
            continue;
        }
        match image_data_uri(archive, &resolve_path(doc_dir, src)) {
            Some(uri) => out.push_str(&format!("src=\"{}\"", uri)),
            None => out.push_str(&html[start..end + 1]),
        }
    }
    out.push_str(&html[pos.min(html.len())..]);
    out
}

/// 解析 OPF：返回 (manifest: id → (href, media-type), spine 顺序, 书名)。
fn parse_opf(opf: &str) -> (BTreeMap<String, (String, String)>, Vec<String>, String) {
    let mut manifest: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut title = String::new();
    let lower = opf.to_lowercase();
    // manifest 条目
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("<item ") {
        let start = pos + rel;
        let end = match opf[start..].find('>') {
            Some(e) => start + e,
            None => break,
        };
        let attrs = parse_attrs(&opf[start..=end]);
        if let (Some(id), Some(href)) = (attrs.get("id"), attrs.get("href")) {
            let media = attrs.get("media-type").cloned().unwrap_or_default();
            manifest.insert(id.clone(), (href.clone(), media));
        }
        pos = end;
    }
    // spine 条目
    pos = 0;
    while let Some(rel) = lower[pos..].find("<itemref ") {
        let start = pos + rel;
        let end = match opf[start..].find('>') {
            Some(e) => start + e,
            None => break,
        };
        let attrs = parse_attrs(&opf[start..=end]);
        if let Some(idref) = attrs.get("idref") {
            spine.push(idref.clone());
        }
        pos = end;
    }
    // 书名
    if let Some(s) = lower.find("<dc:title>") {
        if let Some(e) = opf[s..].find("</dc:title>") {
            title = opf[s + "<dc:title>".len()..s + e].trim().to_string();
        }
    }
    (manifest, spine, title)
}

/// container.xml → OPF 路径。
fn find_opf_path<R: Read + std::io::Seek>(archive: &mut zip::ZipArchive<R>) -> Option<String> {
    let xml = read_zip_entry(archive, "META-INF/container.xml")?;
    let xml = String::from_utf8_lossy(&xml);
    let key = "full-path=\"";
    let start = xml.find(key)? + key.len();
    let end = xml[start..].find('"')? + start;
    Some(xml[start..end].to_string())
}

fn render_preview(input: &str, output_dir: &str) -> Result<String, String> {
    let file = std::fs::File::open(input).map_err(|e| format!("打开 EPUB 失败: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 EPUB 失败: {e}"))?;
    // 输出目录可能不存在，自行创建保证插件可独立调用
    std::fs::create_dir_all(output_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;

    let opf_path = find_opf_path(&mut archive).ok_or("缺少 META-INF/container.xml")?;
    let opf_dir = match opf_path.rfind('/') {
        Some(i) => opf_path[..=i].to_string(),
        None => String::new(),
    };
    let opf_bytes = read_zip_entry(&mut archive, &opf_path).ok_or("读取 OPF 失败")?;
    let opf = String::from_utf8_lossy(&opf_bytes).to_string();
    let (manifest, spine, title) = parse_opf(&opf);

    // 内联全部 CSS（manifest 值为 (href, media-type)，href 才是实际路径）
    let mut css = String::new();
    for (href, media) in &manifest {
        if media.1 == "text/css" {
            if let Some(bytes) = read_zip_entry(&mut archive, &resolve_path(&opf_dir, &media.0)) {
                css.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }

    // 按 spine 顺序拼接正文：图片相对各文档目录解析并内联为 data URI
    let mut body = format!("<h1>{}</h1>\n", title);
    for idref in &spine {
        if let Some((href, _)) = manifest.get(idref) {
            let full = resolve_path(&opf_dir, href);
            let doc_dir = match full.rfind('/') {
                Some(i) => full[..=i].to_string(),
                None => String::new(),
            };
            if let Some(bytes) = read_zip_entry(&mut archive, &full) {
                let xhtml = String::from_utf8_lossy(&bytes);
                let section = strip_scripts(&extract_body(&xhtml));
                body.push_str(&inline_images(&section, &doc_dir, &mut archive));
                body.push('\n');
            }
        }
    }

    let html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{}</title><style>body{{max-width:920px;margin:0 auto;padding:24px 32px;}} img{{max-width:100%;}}{}</style></head><body>{}</body></html>",
        title, css, body
    );

    let out_path = Path::new(output_dir).join("preview.html");
    std::fs::write(&out_path, html).map_err(|e| format!("写出预览失败: {e}"))?;
    Ok(out_path.to_string_lossy().into_owned())
}

fn main() {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        eprintln!("读取请求失败");
        std::process::exit(1);
    }
    let req: Request = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            println!("{}", serde_json::json!({"kind":"error","message":format!("请求解析失败: {e}")}));
            return;
        }
    };
    let result = match req.action.as_str() {
        "render_preview" => render_preview(&req.input, &req.output_dir),
        other => Err(format!("不支持的动作: {other}")),
    };
    match result {
        Ok(output) => println!("{}", serde_json::json!({"kind":"result","output":output,"files":[]})),
        Err(e) => println!("{}", serde_json::json!({"kind":"error","message":e})),
    }
}
