# 贡献指南（社区插件收录）

感谢向 rustmd 社区插件仓库贡献插件。收录前请完整阅读本清单，审核将逐项核对。

## 一、技术要求（硬性）

| 项 | 要求 |
|---|---|
| 契约 | 遵循 rustmd 插件契约 v2：包内含 `plugin.json`（`protocolVersion: 2`、相对路径 `entry`、最小化 `capabilities`、`timeoutSecs`） |
| 清单 | 包内 `manifest.json` 全字段必填（id/name/description/category/version/apiVersion/platforms/downloadUrl/sizeBytes/installedSizeBytes/sha256/license） |
| API 版本 | `apiVersion` 与当前宿主 `PLUGIN_API_VERSION` 一致，否则拒绝运行 |
| 平台声明 | `platforms` 如实声明（windows/macos/linux）；无法在全部平台构建的需注明原因 |
| 完整性 | `sha256` 必填（CI 自动注入并写入 index.json），否则在线安装被宿主拒绝 |
| 安全 | 禁止网络遥测、禁止读取插件工作目录与用户文档目录之外的任意路径、禁止绝对路径与 `..` 穿越 |

## 二、审核清单（维护者核对）

- [ ] `id` 全仓库唯一，命名规范：小写下划线（如 `demo_plugin`），不与官方插件（`typst_export`/`convert_md`/`shell_integration`）及已有社区插件重复
- [ ] 能力最小化：`capabilities` 只声明实际需要的 action
- [ ] 单文件功能验证：sample 输入在 Windows 下本地跑通（维护者补跑 macOS/Linux CI）
- [ ] 错误写 stderr、结果写 stdout，退出码非 0 表示失败；不常驻、不 fork 子进程
- [ ] License 文件齐全；引入第三方依赖符合其许可证
- [ ] 描述与 README 与实际行为一致，无夸大或误导

## 三、收录流程

1. Fork 本仓库，在 `plugins/<你的插件id>/` 下创建 crate（Cargo.toml + src/ + plugin.json）；
2. 本地 `cargo build --release` 通过后提交 PR；
3. 维护者审核通过并合入后，CI 自动完成三平台构建与 `index.json` 更新；
4. 维护者打 tag（`plugin-<id>-vX.Y.Z`）触发对应插件发布。

## 四、发布与更新

- 每次版本更新：改 crate 内版本号 + 更新 PR 描述中的变更说明，审核合入后由维护者打 tag；
- 主仓库 `PLUGIN_API_VERSION` 升级时，不兼容的插件会在宿主中标记「API 版本不匹配」，作者应尽快适配；
- 违规插件（恶意行为、隐私问题）将被从 `index.json` 移除并在 Release 说明中公示。
