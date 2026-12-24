# rustmd-community-plugins

> rustmd 社区插件聚合仓库——社区插件的统一收录、构建与发布地。
> 宿主项目：[rustmd](https://github.com/likangcai/rustmd) · 插件契约：`docs/PLUGIN_PROTOCOL.md`（主仓库）

## 定位

官方自带插件（`typst_export` / `convert_md` / `shell_integration`）在 rustmd 主仓库维护；本仓库收录**社区/第三方插件**，统一提供：

- 多平台构建（Windows x86_64 / macOS / Linux）
- 三平台离线包发布（GitHub Releases + Gitee 镜像）
- `index.json` 社区源清单（CI 自动生成，sha256/体积自动注入）

用户在 rustmd 插件管理页添加本仓库的 `index.json` 地址即可发现并安装社区插件：

```
https://github.com/likangcai/rustmd-community-plugins/releases/download/index/index.json
```

## 目录结构

```text
├── plugins/<id>/           # 每个社区插件一个 crate 目录
│   ├── Cargo.toml
│   ├── plugin.json         # v2 契约描述符（entry/capabilities/timeoutSecs）
│   └── src/
├── pack.mjs                # 跨平台构建 + 打包 + 生成 index.json
├── index.json              # 社区源清单（CI 自动生成，勿手改）
├── .github/workflows/plugins.yml
└── CONTRIBUTING.md         # 收录标准与审核清单
```

## 快速开始（插件作者）

1. 参考 `CONTRIBUTING.md` 与主仓库 `docs/PLUGIN_PROTOCOL.md` 编写插件（Rust crate + `plugin.json`）；
2. 提交 PR 到本仓库，通过审核与 CI 三平台构建；
3. 合入后由维护者打 tag 发布，`index.json` 自动更新；
4. 用户在插件管理页即可搜索/安装（社区卡片带「社区」徽标）。

## 版本与发布

- 每插件独立 semver；tag 命名 `plugin-<id>-vX.Y.Z` 触发对应插件打包
- 资产命名：`<id>-vX.Y.Z-<os>-<arch>.zip`（扁平命名，与宿主 `download_url_candidates` 契约一致）
- 推送 tag `index` 或 `plugins` 触发全量 index.json 发布

## 打包命令速查

```bash
# 本地验证（改代码后必跑）
npm install                        # 首次或依赖变更后
node pack.mjs                      # 构建全部插件 + 打包三平台当前平台资产 + 生成 index.json
node pack.mjs --skip-build         # 跳过 cargo build，仅重打包（调 manifest 后快速验证）

# 单插件构建调试
cd plugins/<id> && cargo build --release

# 测试（插件内如有单测）
cd plugins/<id> && cargo test

# 发布（维护者）
git tag plugins && git push origin plugins    # 触发三平台 CI 并发布插件资产
git tag index && git push origin index        # 触发 index.json 发布（宿主社区源地址）
```

CI（`.github/workflows/plugins.yml`）三平台矩阵构建：手动触发仅产出 artifacts 验证；推送 tag 后自动发布到 Releases（`plugins` 标签 = 插件 zip，`index` 标签 = index.json）。

## 相关文档

- [插件契约（主仓库）](https://github.com/likangcai/rustmd/blob/master/docs/PLUGIN_PROTOCOL.md)
- [社区插件拆分规划（主仓库）](https://github.com/likangcai/rustmd/blob/master/docs/COMMUNITY_PLUGINS_PLAN.md)
- [收录标准（CONTRIBUTING.md）](CONTRIBUTING.md)
