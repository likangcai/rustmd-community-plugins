# 离线包目录（offline_package）

按平台存放各插件的离线安装 zip，**Gitee 镜像同名结构可直接下载**，国内用户无需访问 GitHub Releases。

| 目录 | 内容 |
|---|---|
| `windows/` | Windows x86_64 侧车插件 zip |
| `mac/` | macOS 侧车插件 zip |
| `linux/` | Linux 侧车插件 zip |

## 使用方式

1. **离线导入**：下载对应平台 zip → 主程序「插件管理 → 导入离线包」，纯本地校验（manifest 结构 / apiVersion / 平台 / 包内 SHA256 / 路径穿越防护），断网可用。
2. **在线安装**：插件管理页添加社区源 `index.json`（GitHub Releases 的 `index` 标签资产），SHA256 强校验后安装。

## 更新流程

- 本地：`node pack.mjs` 打包后自动同步到本目录（按 zip 文件名中的平台段分发）。
- CI：推送 tag `plugins` / `index` 触发三平台矩阵构建，`offline-package` 任务将三平台产物按目录回写本仓库并提交。

> 注意：zip 为二进制构建产物，目录只保留**最新版本**；历史版本通过 GitHub Releases 的 tag `plugins` 获取。
