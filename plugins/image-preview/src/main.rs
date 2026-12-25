// image_preview 社区插件：将图片渲染为自包含 HTML 只读预览。
// 契约 v2：stdin 读入单行 JSON 请求（render_preview），stdout 输出 JSON 行结果。
// 纯 Rust 实现（base64），图片经 data URI 内联，无外部依赖；内容由宿主沙箱展示。

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    action: String,
    input: String,
    output_dir: String,
}

/// 按扩展名推断 MIME 类型。
fn mime_of(ext: &str) -> Option<&'static str> {
    match ext {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        "ico" => Some("image/x-icon"),
        "avif" => Some("image/avif"),
        _ => None,
    }
}

/// 深浅色通用的中性背景 + 居中展示；透明区域不刺眼。
fn preview_html(title: &str, data_uri: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{title}</title>\
<style>body{{margin:0;min-height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;\
background:repeating-conic-gradient(#e8e8e8 0% 25%, #f8f8f8 0% 50%) 50%/24px 24px;}}\
img{{max-width:92vw;max-height:82vh;box-shadow:0 2px 16px rgba(0,0,0,.18);background:#fff;}}\
p{{font-size:12px;color:#666;margin:12px 0 0;}}</style></head>\
<body><img src=\"{data_uri}\" alt=\"{title}\"><p>{title}</p></body></html>"
    )
}

/// 读取图片字节并组装自包含 HTML，返回输出文件路径。
fn render_preview(input: &str, output_dir: &str) -> Result<String, String> {
    std::fs::create_dir_all(output_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    let ext = std::path::Path::new(input)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mime = mime_of(&ext).ok_or_else(|| format!("不支持的图片格式: {ext}"))?;

    let bytes = std::fs::read(input).map_err(|e| format!("读取图片失败: {e}"))?;
    if bytes.is_empty() {
        return Err("文件为空".into());
    }
    use base64::Engine;
    let data_uri = format!("data:{};base64,{}", mime, base64::engine::general_purpose::STANDARD.encode(&bytes));

    let title = std::path::Path::new(input)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "图片".into());
    // HTML 属性转义：文件名中可能出现的引号会破坏属性
    let title = title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");

    let html = preview_html(&title, &data_uri);
    let out_path = std::path::Path::new(output_dir).join("preview.html");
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
