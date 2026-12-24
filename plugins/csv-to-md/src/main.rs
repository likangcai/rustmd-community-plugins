// csv_to_md 社区插件：将 CSV 表格转换为 Markdown 表格。
// 契约：--input <csv 文件> --output-dir <目录>，输出 <输入名>.md。
// 支持 RFC 4180 引号字段（含内嵌逗号与 "" 转义）；输出中的竖线会被转义，避免破坏表格结构。
// 错误写 stderr，结果路径写 stdout，单次调用即退出。

/// 解析单行 CSV（含引号字段支持），返回字段列表。
fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                ',' => {
                    fields.push(field.trim().to_string());
                    field = String::new();
                }
                '"' => in_quotes = true,
                _ => field.push(c),
            }
        }
    }
    fields.push(field.trim().to_string());
    fields
}

/// 单元格内容转义竖线，避免破坏 Markdown 表格结构。
fn escape_cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn to_markdown_table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut out = String::new();
    if rows.is_empty() || cols == 0 {
        return out;
    }
    let cell = |v: &str| format!("| {} ", escape_cell(v));
    // 表头 + 分隔行 + 数据行
    out.push_str(&rows[0].iter().map(|v| cell(v)).collect::<String>());
    out.push_str("|\n");
    out.push_str(&"| --- ".repeat(cols));
    out.push_str("|\n");
    for row in &rows[1..] {
        out.push_str(&row.iter().map(|v| cell(v)).collect::<String>());
        for _ in row.len()..cols {
            out.push_str("|  ");
        }
        out.push_str("|\n");
    }
    out
}

/// CSV 全文 → Markdown 表格（解析行内的引号换行字段）。
fn csv_to_markdown(csv: &str) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut record = String::new();
    let mut in_quotes = false;
    for line in csv.lines() {
        if !in_quotes {
            record = line.to_string();
        } else {
            record.push('\n');
            record.push_str(line);
        }
        // 引号数量为偶数 = 引号闭合，该行是一条完整记录
        if record.matches('"').count() % 2 == 0 {
            rows.push(parse_csv_line(&record));
            record = String::new();
        } else {
            in_quotes = true;
        }
    }
    if !record.is_empty() {
        rows.push(parse_csv_line(&record));
    }
    to_markdown_table(&rows)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut input: Option<String> = None;
    let mut output_dir: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => input = args.get(i + 1).cloned(),
            "--output-dir" => output_dir = args.get(i + 1).cloned(),
            _ => {}
        }
        i += 1;
    }

    let result = (|| -> Result<String, String> {
        let input = input.ok_or("缺少 --input 参数")?;
        let output_dir = output_dir.ok_or("缺少 --output-dir 参数")?;
        let csv = std::fs::read_to_string(&input).map_err(|e| format!("读取输入失败: {e}"))?;
        let table = csv_to_markdown(&csv);
        let stem = std::path::Path::new(&input)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "table".into());
        let out_path = std::path::Path::new(&output_dir).join(format!("{stem}.md"));
        std::fs::write(&out_path, format!("{table}\n")).map_err(|e| format!("写出结果失败: {e}"))?;
        Ok(out_path.to_string_lossy().into_owned())
    })();

    match result {
        Ok(path) => println!("{path}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_basic_csv() {
        let md = csv_to_markdown("名称,数量\n苹果,3\n香蕉,5");
        assert!(md.contains("| 名称 | 数量 |"));
        assert!(md.contains("| --- | --- |"));
        assert!(md.contains("| 苹果 | 3 |"));
        assert!(md.contains("| 香蕉 | 5 |"));
    }

    #[test]
    fn handles_quoted_fields_with_commas() {
        let md = csv_to_markdown("名称,说明\n\"苹果, 香蕉\",10");
        // 引号内的逗号不应拆列：整格保持「苹果, 香蕉」且不额外加引号
        assert!(md.contains("| 苹果, 香蕉 | 10 |"), "引号内逗号不拆列: {md}");
    }

    #[test]
    fn escapes_pipes_in_cells() {
        let md = csv_to_markdown("a|b,c");
        assert!(!md.contains("|a|") || md.contains("\\|"), "竖线应被转义: {md}");
        assert!(md.contains("\\|"));
    }
}
