# 版本发布规范（Tabhouse 标签屋）

> 本文件是项目件：按项目实际发布渠道改写，并在 project-guide「项目专属流程」登记。

适用：「准备发布新版本」「出个新版本」等。

查信息、写日志可以直接做；改版本号、更新 changelog、打 tag、推送，都等用户确认后再做。

## 1. 定版本号

- 版本号位置（四处要一致）：`package.json` 的 `version`、`src-tauri/tauri.conf.json` 的 `version`、`src-tauri/Cargo.toml` 第 3 行、`src-tauri/Cargo.lock` 里 `donutbrowser` 那一项
- 从 0.1.0 起步，语义化版本（MAJOR.MINOR.PATCH），不回退。`git tag -l` 只看本仓库的标签（上游标签不拉）

## 2. 写更新日志

- 技术日志：`git log <上一个 tag>..HEAD --oneline`，按 type 归类
- 发布说明：GitHub Release 由 `--generate-notes` 自动生成；需要用户能看懂的说明时，另外写好贴进 Release

## 3. 展示，等确认

展示新版本号、技术日志、发布说明草稿，确认后再改版本号、提交、打 tag。

## 4. 发布：GitHub Actions 签名、公证、发到 Releases

1. 改好四处版本号并提交，推送 `main`（推送需用户授权）
2. 打标签并推送：`git tag vX.Y.Z && git push origin vX.Y.Z`（推送需用户授权）
3. `.github/workflows/release.yml` 自动执行：编译 arm64 → 用 Developer ID 签名 → 苹果公证并装订 → 校验签名 → 重做带安装布局的 DMG → 生成 `SHA256SUMS.txt` → 创建 GitHub Release
4. 盯构建：`gh run watch <run-id> --repo dev-longshun/tabhouse --exit-status`，失败看 `gh run view <run-id> --repo dev-longshun/tabhouse --log-failed`
5. 软件内更新器每小时查 `dev-longshun/tabhouse` 的最新 Release，下载 `_aarch64.dmg`、按 `SHA256SUMS.txt` 校验后替换并重启。只有正式版会更新，本地调试版（`dev-` 版本号）不会

## 签名所需的 Secrets

都在 GitHub 仓库的 Secrets 里，由用户在自己的终端用 `gh secret set` 设置，值不经过对话：

- `APPLE_CERTIFICATE`（p12 的 base64）、`APPLE_CERTIFICATE_PASSWORD`
- `APPLE_SIGNING_IDENTITY`（`Developer ID Application: ...`）
- `APPLE_ID`、`APPLE_PASSWORD`（App 专用密码）、`APPLE_TEAM_ID`

签名身份不变，macOS 的权限授权（摄像头、麦克风等）在升级后保留。

## 标签打错了

已推送的标签要删除重打，先问用户；默认改用下一个补丁号（如 v0.1.1），不删已发布的标签。
