# 项目专属指南（Tabhouse 标签屋）

> 本文件是项目件：只写本项目特有的做法，模板同步时不会覆盖。protocol-dev 的通用规则与本文件冲突时，以本文件为准。

## 运行环境与版本底线

- 最低支持版本：macOS 10.13，实际只在 Apple Silicon（arm64）上用和测
- 配置位置：`src-tauri/tauri.conf.json` 的 `bundle.macOS.minimumSystemVersion`；Node 版本在 `.node-version`
- 内核：fingerprint-chromium 的 Mac 版只到 148，不能依赖更高版本 Chromium 的特性。版本号写在 `src-tauri/src/engine.rs`
- 上游留下的工程规范（翻译 11 种语言同步、后端错误码、日志格式、REST 与 OpenAPI 同步、界面配色）见 `codebase-guide.md`，改对应区域前先读那一节

## 构建与验证

- 全量验证：`pnpm test`，以原始退出码为准；界面或打包效果按下方运行策略实测。

- 检查：`pnpm format && pnpm lint`（含 biome、tsc、clippy、typos）
- 单元测试：按模块筛着跑，如 `cd src-tauri && cargo test --lib extension_manager`；全量执行 `pnpm test` 时保留退出状态，输出过长可在运行结束后筛选日志。
- 运行策略：允许在本机运行验证。只用 `pnpm tauri build --debug --bundles app` 打出 `src-tauri/target/debug/bundle/macos/Tabhouse.app` 再 `open`，不用 `pnpm tauri dev`（会因为摄像头权限崩掉）
- 浏览器里的效果用 CDP 看（启动参数里有 `--remote-debugging-port`），不截用户的屏幕
- 加 Tauri 命令要同时登记：`lib.rs` 的 `generate_handler`、改团队数据的还要进 `team_roles.rs`、`e2e/coverage-map.mjs` 分配一次

## 调试

- 日志写法：Rust 用 `log::info!` 等，格式和级别规则见 `codebase-guide.md`「Writing log lines」；前端未捕获的错误会以 `webview` 为 target 进 app 日志
- 日志位置：`~/Library/Logs/com.tabhouse.browser/TabhouseDev.log`（调试版）或 `Tabhouse.log`（正式版）；每个配置的出网进程另有 `$TMPDIR/donut-proxy-<config_id>.log`
- 数据目录：`~/Library/Application Support/TabhouseDev/`（调试版）或 `Tabhouse/`（正式版），两者不互通

## 新文件登记

- 新 Rust 模块：在 `src-tauri/src/lib.rs` 里 `mod`
- 新 Tauri 命令：见上面「构建与验证」最后一条
- 新界面文案：11 个 `src/i18n/locales/*.json` 全部加键
- 新的自带扩展：源码放 `extensions/<名字>/`

## MCP 工具克制原则

- **保持精简**：MCP 工具定义会持续占用上下文，只保留关键、高频常用的能力，不为低频设置项随意新增工具。
- **能改 JSON 就不开 MCP**：已落盘为本地 JSON（如 `app_settings.json` 等配置文件）且直接修改即可生效的能力，直接改文件即可，不再额外暴露 MCP 工具。
- **只给不好改的能力开 MCP**：仅当操作涉及运行态控制（如启动/停止浏览器、CDP 交互）、复杂校验/加密/内存态同步等不适合直接改文件的场景时，才新增 MCP 工具。

## 项目专属流程

- 版本发布 → `references/release-guide.md`

## 踩过的坑

- 端口 9333 是 media-hub 专用的 Chrome，测试别占用
- 开着 Clash Verge 的 TUN 时，`dialer` 的一个测试会误报失败，属于环境问题；pre-commit 因此失败时，手动跑 clippy、biome、tsc、typos 确认，再 `--no-verify` 提交
- pre-commit 依赖本机装了 `typos`
- 上游的大部分 E2E 测试需要 Wayfern 和 Donut 的凭据，本项目跑不了，不用硬跑
- 上游的 614 个标签会和我们的版本号撞名：`upstream` 已设 `tagOpt --no-tags`，不要再拉它的标签
- 搜索引擎是「No Search」时，Chromium 用第三方新标签页，它不支持自定义快捷方式（`custom_links`）；新标签页快捷方式靠 `extensions/newtab` 扩展实现
- 改正在运行的配置的 `Preferences` 没用，浏览器退出时会覆盖；要改就先关掉那个配置
