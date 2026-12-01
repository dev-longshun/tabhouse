# 功能区域地图（Tabhouse 标签屋）

> 本文件是 bug-patrol 的排查坐标系：把项目拆成若干功能区，每区记录核心文件、风险等级、检查点。排查时对照本表定位区域，排查结果写入 `00_debug-notes/bug-patrol/`。风险等级：🔴 高 / 🟡 中 / 🟢 低。

## R1 内核与启动 🔴

- **核心文件**：
  - `src-tauri/src/engine.rs`（fingerprint-chromium 下载、启动参数、指纹种子）
  - `src-tauri/src/wayfern_manager.rs`、`src-tauri/src/browser_runner.rs`、`src-tauri/src/browser.rs`
  - `src-tauri/src/downloader.rs`、`src-tauri/src/extraction.rs`
- **检查点**：
  - [ ] 同一配置每次启动的指纹参数一致（种子、平台、时区、语言）
  - [ ] 浏览器退出、崩溃、被杀时，出网进程和锁都被清理
  - [ ] 不用到高于 148 的 Chromium 特性和启动参数

## R2 网络与出网 🔴

- **核心文件**：
  - `src-tauri/src/bin/proxy_server.rs`、`src-tauri/src/proxy_server.rs`、`src-tauri/src/proxy_runner.rs`
  - `src-tauri/src/physical_route.rs`（直连绕过 TUN，走物理网卡）、`src-tauri/src/dialer.rs`
  - `src-tauri/src/profile_dns.rs`、`src-tauri/src/ip_utils.rs`、`src-tauri/src/xray/`、`src-tauri/src/vpn/`
- **检查点**：
  - [ ] 直连配置不走 Clash TUN，DNS 也不拿到假地址
  - [ ] 代理断开时不悄悄回落到本机网络
  - [ ] 日志里不出现目标域名、凭据、真实 IP

## R3 配置（profile） 🟡

- **核心文件**：
  - `src-tauri/src/profile/`（`manager.rs`、`types.rs`、`patch.rs`、`trash.rs`）
  - `src-tauri/src/cookie_manager.rs`、`src-tauri/src/local_storage.rs`
- **检查点**：
  - [ ] 正在运行的配置不被改写文件（Preferences、cookie）
  - [ ] 删除走回收站，可恢复

## R4 扩展 🟡

- **核心文件**：
  - `src-tauri/src/extension_manager.rs`（扩展库、扩展组、默认组合并、按配置展开）
  - `src-tauri/src/extension_fetch.rs`（Web Store 下载、CRX3 拆包）
  - `src/components/extension-management-dialog.tsx`
  - `extensions/newtab/`（自带的新标签页扩展）
- **检查点**：
  - [ ] 默认组和配置自己的组合并后不重复加载同一个扩展
  - [ ] 扩展 ID 稳定（`give_portable_id`），重启后扩展数据不丢
  - [ ] 新标签页扩展在「No Search」搜索引擎下生效

## R5 本地 API 与 MCP 🟡

- **核心文件**：
  - `src-tauri/src/api_server.rs`（REST，端口 10118）、`src-tauri/src/mcp_server.rs`
  - `src-tauri/src/cdp_target.rs`、`src-tauri/src/wayfern_cdp.rs`
- **检查点**：
  - [ ] 新接口同步进 OpenAPI（见 `codebase-guide.md`）
  - [ ] 不带令牌的请求被拒

## R6 软件更新与发布 🔴

- **核心文件**：
  - `src-tauri/src/app_auto_updater.rs`、`src-tauri/build.rs`
  - `.github/workflows/release.yml`、`scripts/build-macos-dmg.sh`
- **检查点**：
  - [ ] 只读 `dev-longshun/tabhouse` 的 Release，按 `SHA256SUMS.txt` 校验
  - [ ] 调试版（`dev-` 版本号）不触发更新
  - [ ] 签名身份不变，升级后系统权限保留

## R7 界面 🟢

- **核心文件**：
  - `src/app/page.tsx`、`src/components/`、`src/i18n/locales/`
- **检查点**：
  - [ ] 新文案 11 种语言都有
  - [ ] 颜色只用主题变量

---

## 排查状态总览

排查后在此登记各区状态（✅ 已排查 / 🔄 需复查 / ⬜ 未排查）与基线 commit：

- R1 内核与启动：⬜ 未排查
- R2 网络与出网：⬜ 未排查
- R3 配置（profile）：⬜ 未排查
- R4 扩展：⬜ 未排查
- R5 本地 API 与 MCP：⬜ 未排查
- R6 软件更新与发布：⬜ 未排查
- R7 界面：⬜ 未排查
