#!/usr/bin/env node
/**
 * rustmd-community-plugins 打包脚本：
 *   node pack.mjs [--skip-build]
 *
 * 1. 扫描 plugins/ 下全部社区插件 crate（含 catalog.json + plugin.json）
 * 2. cargo build --release（--skip-build 跳过）
 * 3. 逐插件生成 manifest.json + plugin.json 并打包 zip（Windows Compress-Archive / 其余 zip CLI）
 * 4. 聚合生成 index.json（sha256/体积自动注入，宿主社区源直接引用）
 *
 * 产物位于 dist/，上传到 GitHub Releases：
 *   - 各插件 zip → `plugins` 标签
 *   - index.json → `index` 标签
 * 资产命名：<id>-v<version>-<os>-<arch>.zip（与宿主 download_url_candidates 契约一致）
 */
import { execSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const dist = path.join(root, 'dist');
const skipBuild = process.argv.includes('--skip-build');
const syncOnly = process.argv.includes('--sync-offline');
const API_VERSION = 1;
const PLUGIN_LIMIT = 200;

// 平台架构标签（os-arch），如 windows-x86_64
// 平台架构标签：win/mac/linux + x64/arm64（与主程序 release.yml 资产命名规则一致）
const osTag = { win32: 'win', darwin: 'mac', linux: 'linux' }[process.platform] ?? process.platform;
// catalog.platforms 使用完整平台名（windows/macos/linux），用于平台匹配
const osFull = { win32: 'windows', darwin: 'macos', linux: 'linux' }[process.platform] ?? process.platform;
const archTag = process.env.ARCH_TAG ?? ({ x64: 'x64', arm64: 'arm64' }[process.arch] ?? 'x64');
const exeExt = osTag === 'win' ? '.exe' : '';
// 交叉编译目标（如 aarch64-apple-darwin）：设置后 cargo 与产物路径按 target 三元组展开
const rustTarget = process.env.RUST_TARGET ?? '';
const isWindows = osTag === 'win';

// 宿主侧引用的资产发布地址（GitHub 为准，Gitee 镜像同名）
const GITHUB_ASSET_BASE = 'https://github.com/likangcai/rustmd-community-plugins/releases/download/plugins';
const INDEX_ASSET_URL = 'https://github.com/likangcai/rustmd-community-plugins/releases/download/index/index.json';

// 离线包目录：按平台存放 zip（人工下载用，Gitee 镜像同名结构可直接下载）；
// 宿主社区源仍走 Releases 的 index.json，两者互不影响
const OFFLINE_DIR = path.join(root, 'offline_package');
const REPO_RAW_BASE = 'https://github.com/likangcai/rustmd-community-plugins/raw/main';

// CI 独立模式：dist/ 由 artifacts 下载填充，仅同步到 offline_package/ 后退出
if (syncOnly) {
  syncOfflinePackage();
  process.exit(0);
}

function discoverPlugins() {
  const dir = path.join(root, 'plugins');
  if (!fs.existsSync(dir)) return [];
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const catalogPath = path.join(dir, entry.name, 'catalog.json');
    if (fs.existsSync(catalogPath)) {
      out.push({
        dir: path.join(dir, entry.name),
        catalog: JSON.parse(fs.readFileSync(catalogPath, 'utf8')),
      });
    }
  }
  return out;
}

function sha256Of(file) {
  return createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

// 同步 dist/*.zip 到 offline_package/<平台>/（人工下载用，Gitee 镜像同名结构可直接下载）
function syncOfflinePackage() {
  const zips = fs.readdirSync(dist).filter((f) => f.endsWith('.zip'));
  for (const zip of zips) {
    const platform = zip.includes('_mac_') ? 'mac' : zip.includes('_linux_') ? 'linux' : 'win';
    const dir = path.join(OFFLINE_DIR, platform);
    fs.mkdirSync(dir, { recursive: true });
    fs.copyFileSync(path.join(dist, zip), path.join(dir, zip));
  }
  console.log(`离线包已同步: offline_package/（${zips.length} 个 zip）`);
}

function zipSync(files, zipPath) {
  fs.rmSync(zipPath, { force: true });
  if (isWindows) {
    execSync(
      `powershell -NoProfile -Command "Compress-Archive -Force -Path '${files.join("','")}' -DestinationPath '${zipPath}'"`,
      { stdio: 'inherit' },
    );
  } else {
    execSync(`zip -j -q '${zipPath}' '${files.join("' '")}'`, { stdio: 'inherit' });
  }
}

if (!fs.existsSync(dist)) fs.mkdirSync(dist, { recursive: true });
const discovered = discoverPlugins();
if (discovered.length === 0) {
  console.error('plugins/ 下没有可打包的插件（需包含 catalog.json）');
  process.exit(1);
}
if (discovered.length > PLUGIN_LIMIT) {
  console.error(`插件数量超出上限 (${PLUGIN_LIMIT})`);
  process.exit(1);
}

const indexEntries = [];
const ids = new Set();

for (const { dir, catalog } of discovered) {
  const id = catalog.id;
  if (!/^[a-z0-9_]+$/.test(id)) {
    console.error(`${id}: id 命名需为小写字母/数字/下划线`);
    process.exit(1);
  }
  if (ids.has(id)) {
    console.error(`${id}: 插件 id 重复`);
    process.exit(1);
  }
  ids.add(id);
  if (!catalog.platforms.includes(osFull)) {
    console.log(`\n=== 跳过 ${id}（不支持 ${osFull}）===`);
    continue;
  }

  console.log(`\n=== 构建 ${id} v${catalog.version} ===`);
  if (!skipBuild) {
    execSync(`cargo build --release${rustTarget ? ` --target ${rustTarget}` : ''}`, { cwd: dir, stdio: 'inherit' });
  }
  const binPath = rustTarget
    ? path.join(dir, 'target', rustTarget, 'release', `${catalog.bin}${exeExt}`)
    : path.join(dir, 'target', 'release', `${catalog.bin}${exeExt}`);
  if (!fs.existsSync(binPath)) {
    console.error(`缺少产物: ${binPath}`);
    process.exit(1);
  }

  const binSize = fs.statSync(binPath).size;
  const assetName = `rustmd_${osTag}_${catalog.version}_${archTag}_${id}.zip`;
  const manifest = {
    id,
    name: catalog.name,
    description: catalog.description,
    category: catalog.category ?? '社区',
    version: catalog.version,
    apiVersion: catalog.apiVersion ?? API_VERSION,
    platforms: catalog.platforms,
    downloadUrl: `${GITHUB_ASSET_BASE}/${assetName}`,
    sizeBytes: binSize,
    installedSizeBytes: binSize,
    sha256: '', // 打包后由 CI 注入
    signature: null,
    license: catalog.license,
    source: 'rustmd-community-plugins',
    preview: catalog.preview ?? null,
  };
  const descriptor = {
    protocolVersion: 2,
    entry: `${catalog.bin}${exeExt}`,
    capabilities: catalog.capabilities,
    timeoutSecs: catalog.timeoutSecs ?? 180,
    description: catalog.description,
  };

  const manifestPath = path.join(dist, 'manifest.json');
  fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
  const descriptorPath = path.join(dist, 'plugin.json');
  fs.writeFileSync(descriptorPath, JSON.stringify(descriptor, null, 2));

  const zipPath = path.join(dist, assetName);
  console.log(`打包 ${assetName}`);
  zipSync([manifestPath, descriptorPath, binPath], zipPath);
  fs.rmSync(manifestPath);
  fs.rmSync(descriptorPath);

  manifest.sha256 = sha256Of(zipPath);
  manifest.sizeBytes = fs.statSync(zipPath).size;
  manifest.installedSizeBytes = binSize;
  indexEntries.push(manifest);
  console.log(`  sha256: ${manifest.sha256}`);
  console.log(`  包体积: ${(manifest.sizeBytes / 1024 / 1024).toFixed(2)} MB`);
}

// 聚合生成社区源 index.json
const index = {
  sourceId: 'rustmd-community-plugins',
  name: 'rustmd 社区插件源',
  official: false,
  homepage: 'https://github.com/likangcai/rustmd-community-plugins',
  plugins: indexEntries,
};
const indexPath = path.join(dist, 'index.json');
fs.writeFileSync(indexPath, JSON.stringify(index, null, 2));
console.log(`\nindex.json 已生成：${indexPath}`);
console.log(`宿主源地址（发布后）：${INDEX_ASSET_URL}`);
console.log('发布步骤：将 dist/*.zip 上传至 Releases 的 `plugins` 标签，dist/index.json 上传至 `index` 标签。');
syncOfflinePackage();
