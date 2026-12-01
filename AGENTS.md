# Tabhouse 标签屋 — Agent 协作协议

> Claude / Codex / Grok 共用本文件（`CLAUDE.md` 是它的软链）。skill 真源在 `.claude/skills/`，`.codex/skills`、`.grok/skills` 软链到同一处。改协议只改本文件，改 skill 只改 `.claude/skills/`。

## 项目定位

自用的多环境浏览器：每个项目或账号一个专用浏览器配置，各自有固定的 IP 和指纹。用来管理海外号（ChatGPT、Claude）和国内创作者号（抖音、B站），并通过本地 API 和 CDP 接自动投稿程序。从 Donut Browser（AGPL-3.0）fork 而来，内核换成 fingerprint-chromium。技术架构：

- 前端：TypeScript · React · Vite（Tauri 2 的 WebView，macOS）
- 后端：Rust · Tauri 2；每个配置启动时另起一个 `donut-proxy` 进程负责出网

改界面去 `src/`；改配置、代理、扩展、内核下载和启动、本地 API 去 `src-tauri/src/`；出网链路（代理、直连走物理网卡、DNS）在 `donut-proxy` 进程里，入口是 `src-tauri/src/bin/proxy_server.rs`。

## 项目基础信息

- **最低支持版本 / 运行环境**：macOS 10.13（`tauri.conf.json`），实际只在 Apple Silicon 上用和测
- **工程文件**：`package.json`（pnpm）· `src-tauri/Cargo.toml` · `src-tauri/tauri.conf.json`
- **语言 / 技术栈**：TypeScript、React、Vite、Rust、Tauri 2；浏览器内核 fingerprint-chromium 148（macOS arm64），代码里浏览器类型仍叫 `wayfern`
- **其他关键配置**：Bundle ID `com.tabhouse.browser`；本地 API 端口 10118；数据目录 `~/Library/Application Support/Tabhouse/`（调试版是 `TabhouseDev/`）；仓库 `dev-longshun/tabhouse`（公开），`upstream` 指向 Donut 原仓库且禁止推送

## 项目结构

- `src/` — React 前端：页面、对话框、表格、11 种语言的翻译（`src/i18n/locales/`）
- `src-tauri/src/` — Rust 后端，命令注册在 `lib.rs`
- `src-tauri/src/engine.rs` — fingerprint-chromium 内核：下载、启动参数、指纹种子
- `src-tauri/src/bin/proxy_server.rs` — `donut-proxy` 出网进程
- `src-tauri/src/app_auto_updater.rs` — 软件内更新，读本仓库的 GitHub Releases
- `extensions/` — Tabhouse 自带的浏览器扩展源码（如 `newtab/` 新标签页快捷方式）
- `.github/workflows/release.yml` — 推 `v*` 标签后构建、签名、公证、发布
- `donut-sync/`、`sdk/`、`e2e/`、`packaging/`、`snap/` — 从上游继承，暂未使用

## 开发协议

开始任务前，先读与任务匹配的 skill 正文。本文件只是索引，读过本文件不等于读过 skill。

`.claude/skills/` 下的通用件由模板仓库统一同步，不在本项目改；本项目专属的规则写在本文件和 `.claude/skills/protocol-dev/references/project-guide.md`。

- `protocol-dev` — 主工作流：代码 / 文档修改、bug 调试、commit、分支合并、版本发布
- `task-dossier` — 大任务分阶段开发、跨会话续接
- `model-handoff` — 把机械、高 token 的子任务外包给另一个模型（默认 Grok），回收后验收
- `bug-patrol` — 系统化排查 bug 并追踪进度
- `sync-skills` — 把本项目协议适配同步到本机其他仓库
- `web-frontend-baseline` — 改 `src/` 下的 React 前端时，选型与组件复用以项目已有为准
- `repo-detach-reset` — 用户要求把本仓库和上游 Donut 彻底断开时（删历史、断上游都要用户另外点头；AGPL 的许可证和版权声明保留）
- `ui-wireframe-review` — 做新页面或布局重做前，先出多版线框图给用户审

- 生成 commit / merge 信息前，必须读 `.claude/skills/protocol-dev/references/commit-guide.md`；合并分支前必须读 `merge-guide.md`，合并一律 `--no-commit --no-ff`。
- 普通开发只走 `protocol-dev` 这一个主工作流，用户点名的专项 skill 可以叠加。
- 先给方案；用户回复「执行 / 开始开发 / 改吧 / 做吧」后直接实现并验证，不再插入规格文档、计划文档、TDD、代码审查等关卡。
- 未经用户要求，不创建设计文档，不 `git commit`。
- 同一规则多处出现时，以更具体、离当前任务更近的文件为准。需要背景时看 `README.md`、`.claude/skills/protocol-dev/references/codebase-guide.md`（上游留下的工程规范：翻译、错误码、日志、OpenAPI、配色）。

## 红线

- **删除只用 `trash`**：禁止 `rm` / `rm -rf` / `git clean -f`。
- **危险 git 前先备份**：`git reset --hard` / `git checkout -- .` / `git restore` / `git filter-branch` 等可能丢文件的命令，先备份受影响文件。
- **平台底线**：macOS 用 Apple Silicon 实测；fingerprint-chromium 的 Mac 版只到 148，不能依赖更高版本 Chromium 的特性（见 `protocol-dev/references/project-guide.md`）。
- **公开仓库**：仓库是公开的。证书、密码、家里 IP、个人邮箱、账号 cookie 一律不进仓库和提交；签名证书和 Apple 账号只放 GitHub Secrets。本地分支 `backup/pre-scrub` 带改写前的历史，永远不推送。
- **不推上游**：`upstream` 只用来拉代码，不推送、不对它开 PR、不触发它的 Actions；`gh` 命令一律带 `--repo dev-longshun/tabhouse`。
