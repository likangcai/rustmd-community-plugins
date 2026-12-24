// rustmd 社区插件最小示例：接收 --input 与 --output-dir，
// 将输入文本转成一行摘要 Markdown 写入输出目录。
// 错误写 stderr，结果路径写 stdout，单次调用即退出。
use std::fs;
use std::path::PathBuf;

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
        let content = fs::read_to_string(&input).map_err(|e| format!("读取输入失败: {e}"))?;
        let summary: String = content
            .lines()
            .take(10)
            .collect::<Vec<_>>()
            .join(" ");
        let out_path = PathBuf::from(&output_dir)
            .join("hello_community.md");
        fs::write(&out_path, format!("> hello_community 摘要：\n>\n> {summary}\n"))
            .map_err(|e| format!("写出结果失败: {e}"))?;
        Ok(out_path.to_string_lossy().into_owned())
    })();

    match result {
        Ok(path) => {
            println!("{path}");
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
