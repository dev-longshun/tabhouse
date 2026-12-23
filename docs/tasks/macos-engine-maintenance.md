# 任务档案：Tabhouse 自维护 Mac 内核首版

更新：2026-12-23 14:17。#230、#231、#235、#335、#343、#344、#363、#364、#367、#368 均已完成；#369 已完成「配置级伪装模式分级」全栈产品化（`SpoofingMode::{Pure, MultiAccount}` + 官方 46 档 Mac SKU 查看/自选/重新抽签 + 带风险警示默认关闭的 `canvasNoise` 高级开关，接入宿主后端、设置/新建/编辑配置 UI、11 种语言文案、本地 REST API / OpenAPI、MCP 工具与批量编辑，且完整保护旧配置不静默改写），并基于 `patches/159-stage368-multi-profile-r1`（707 文件，SHA256 `edb090ef...`）完成 Developer ID 签名与 Apple 公证（Submission ID `2c3f7e4e-ce8c-4ebc-b00d-7fba70841696`，`spctl` `Notarized Developer ID`），产出独立公证发布态候选 `artifacts/engine-159-release-r2`（`manifest_sha256` `e4368af2...`，未覆写 `engine-159-release-r1`）并完成隔离宿主受管安装（`require_notarized=true`）与全套回归。生产配置、真实 Profile、seed、Cookie 未改；未推送或打标签发布。

## #231 最终候选与交接（2026-12-16 00:40）

### 用户确认的策略（本阶段执行依据）

- Canvas 扰动只作用于 `getImageData` 读回与 `toDataURL` / `toBlob` / `convertToBlob` 导出；文字布局完全原生。
- 生产 `canvasNoise` 保持关闭；新建 Profile 独立生成 seed，同 Profile 跨上下文/重启稳定；多 seed 验证，不用固定 seed 掩盖语义 bug，也不把关闭扰动当隐私效果证明。
- 性能门槛：读回/导出 p50 ≤5%，整页渲染 ≤15%；不放宽生产超时。

### 最终补丁与源码

- 补丁目录 `patches/159-stage231-final-r1/`：705 文件，SHA256 `afe2df75eccee3e57304e47657e1bd77c352ef20f61fd2a1550b61b9c4b4ee4e`；`PORTING.md` 记录相对 gpu-gating-r1 的全部变更。
- fuzz-0 干净重放 `all_target_bytes_equal=true`，日志 `logs/20261216-002122-engine231-export-final.3evdar`；真实源码/working/manifest 三向核验 passed、0 mismatch、0 unexpected path，报告 `evidence/engine231-verify-final-20261216.json`，日志 `logs/20261216-002221-engine231-verify-final.5CKUqz`。
- 源码仍是 `chromium/src` 分支 `feat/macos-engine-maintenance`、HEAD `feb46ee808abee961e9321277b70b55697d3f8ad`；嵌套 V8 `f2f87d7723b08e31fde6cca9148937ce907309cf` 两个未提交文件保留。变更同步进 `porting/159-first-pass/working/` 后才导出，未 reset、未重同步覆盖旧补丁。

### 语义修复与证据

- measureText：倍率改为 `1.0 + norm_x*1e-5`，空文本 0；主线程/iframe/Offscreen/Worker 四上下文探针宽度均为 95.15625，`evidence/engine231-text-20261215-230355/result.json`。
- Canvas noise-on：全局坐标键、幂等置位、跳过 alpha=0、覆盖全部颜色类型、移除 8px 门限、导出使用私有副本；`evidence/engine231-noise-20261216-001825/result.json` exit 0、failures 空。覆盖分块、越界裁剪、P3、url-vs-readback、blob 污染、convertToBlob、iframe 与 Worker OffscreenCanvas、flat 填充跨上下文，以及 seed 1 / 4294967295 / 三个随机 seed。
- 重启稳定：同 seed 新 user-data-dir 的 full/small/iframe/worker hash 与首次逐项相等；不同 seed 的 full/iframe/worker/小尺寸 hash 全不与 native 相同，无碰撞。
- 性能：块的 64 像素索引选择替代逐像素哈希后，1280x720 读回 0.69–0.72 ms vs native 0.74 ms；导出 17.1–17.5 ms vs native 17.07 ms（预热后 4 轮、每轮 3 次，取最小值），均在 5% 内。重启 case 只验 hash 稳定，复用 seed1 已计时的同一路径，不重复做性能断言；门槛未改。
- 整页渲染：`tests/engine231-runtime.html` 新增 90 帧代表性页面（文字、色块、路径与 960x540 画布动画）测量，native/seed1/u32max median 均 16.70 ms，ratio 1.0，p95 18.6 ms；`evidence/engine231-runtime-engine231-runtime-final-render-20261216-003853/result.json` exit 0。
- WebGL 扩展门控：12 项 `extension_ungated` 修至 0，`evidence/engine231-gpu-20261215-224552/result.json`。
- UA 148 表审计：`kChromiumVersions` / `kEdgeVersions` / `kEdgeUAVersion` 仅定义在 `components/ungoogled/fingerprint_data.h`，运行时不引用；UA/UA-CH 走 `version_info::GetVersionNumber()`。三上下文运行时均 159.0.8154.59，`evidence/engine231-ua-20261216/`；死数据不重写。
- Audio/font/clientRects/WebGL 正常语义与 binding 作用域：最终 runtime audit 三模式全 exit 0，`evidence/engine231-runtime-engine231-runtime-final-render-20261216-003853/`。
- 合成配置：identity audit 新建两个 Profile，seed 分别为 2649310589 / 328609967，各自两次启动 stored seed、UA、hardwareConcurrency、canvasNoise=false 一致，三上下文 UA/UA-CH 一致；`evidence/engine231-identity-20261216-003509/result.json` exit 0、failures 空。

### 产物与运行时验证

- 块选择改动真实编译 exit 0：GN `logs/20261216-001317-chromium-gn.FYgbOA`、构建 `logs/20261216-001330-chromium-build.rS7PX9`；最终复跑 `logs/20261216-002309-chromium-gn.MGVqBZ` / `logs/20261216-002322-chromium-build.a0BsyY` 为 no work、exit 0。
- 签名与 600 秒有界 version 预检 exit 0：`logs/20261216-002418-engine-sign-and-preflight.6KgstN`；link exit 0：`logs/20261216-002511-link-development-engine.dLBuDM`。
- 产物仍是 `chromium/src/out/TabhouseDev/Chromium.app`，arm64 component 开发构建，必须保留整个 out 与外部 dylib；主程序 SHA256 仍为 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`，变更在框架组件库。新清单 `evidence/engine231-final-artifact.json`：1009 文件、输入 hash、补丁与两仓修订绑定，主程序 `minos 13.0`、`sdk 26.5`。
- 宿主 smoke exit 0：`test-runs/engine230-q6AnYm/evidence/engine-smoke-20261216-002525/`，日志 `logs/20261216-002525-engine-runtime-smoke.IrbuC9`。SOCKS5、正常页面表单/存储/cookie、MCP、CDP、HTTPS 通过；canvas-disabled 探针宽度三上下文 95.15625、空文本 0、像素/分块/编码差异 0、pixelHash c20daad8。测试后零 Profile，真实账号/Profile 未动。

### 项目验证（原始退出码）

| 套件 | 退出码 | 日志与原因 |
| --- | --- | --- |
| `pnpm test` | 1 | `logs/20261216-002820-engine231-final-pnpm-test.xhfTn5/`；仍是既有 `src-tauri/download-xray.test.mjs` portable license 断言，未改测试或 release workflow |
| 隔离 HOME `cargo test --lib`（在 `src-tauri` 执行） | 101 | `logs/20261216-002936-engine231-final-rust-unit.OUZdOB/`；2052 通过 / 1 失败 / 6 忽略，失败仍为 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`，与记录的 TUN 现象一致，未改网络或跳过断言 |
| `pnpm format` | 0 | `logs/20261216-003125-engine231-final-format.pid3ux/`；未产生新的 tracked diff |
| `pnpm lint` | 0 | `logs/20261216-003230-engine231-final-lint.im65YU/` |
| `git diff --check` | 0 | 工作树 16 项 tracked diff 与既有记录一致，另有本档案与 `src-tauri/target` 未跟踪 |

另有一次 `cargo test --lib` 在仓库根执行、0.09 秒因找不到 `Cargo.toml` 退出 101（`logs/20261216-002912-engine231-final-rust-unit.CJN0Ct/`），该次未运行任何测试；随后在 `src-tauri` 重跑的结果以上表为准。

### 交接边界与未覆盖

- 未干净重建、未验证 bit-for-bit；`minos 13.0` 只核对声明，实际只在 M5 / macOS 26.5.2 实测。
- 未跑完整原生浏览器 E2E（缺环境/凭据）；未登录真实账号或检测站，检测站仅作补充观测的约定未启用。
- 默认/GPU-backed Canvas 的完整尺寸矩阵仍只覆盖 runtime/noise 抽样路径；component 构建保留非阻塞 `ANGLESwapCGLLayer` 重复 ObjC 类警告，一次历史 APFS error 999 根因仍未明。
- 生产 canvasNoise、真实 Profile、seed、代理、VPN/TUN、生产内核均未改；旧 Profile 身份变化与安装升级/迁移留 #235 由用户决定。
- Tabhouse 工作树 `feat/macos-engine-maintenance` HEAD `bbc7f18fe7b2e5dc32b09fd897872d87f8dc5d53`，本阶段代码未提交；原 main 的 mcp_server/locale 改动未触碰。

## #231 当前中间候选与续接（2026-12-15 14:39）

### 本轮新增事实

- 续接已读目标文件、Glint map/help/#230/#231、AGENTS 和 protocol-dev/task-dossier。#230 closed / #231 started 仍为 13:26。两仓、V8 的分支/HEAD 与上一记录一致，两卷已挂载；未创建工作区。Tabhouse 原 16 项 tracked diff 与 #230 的 `tabhouse-source.patch` 逐字一致；原 main 的 mcp_server/locale 改动未触碰。宿主 PID 74706 仍运行，测试前后零 Profile；无重复 open。
- 新增 `scripts/engine231-canvas-matrix.py` 和 `tests/engine231-canvas-matrix.html`。仅跑同一补丁二进制的 native-path、canvas-off seed1、canvas-off u32max；native-path 不等于干净无补丁构建。危险的旧 noise-on 负坐标路径未运行。
- 初始矩阵发现 noise-off 也失败。明确 alpha 断言后，三模式各有 672 项失败：`alpha:false` 画布的 putImageData 仍写入非 1 alpha，HTML/Offscreen 的整图读回及 PNG 导出不同。该路径也存在于固定 Chromium HEAD；不能把它归为开启扰动导致的问题。根因是仅把源 SkImageInfo 标成 opaque，Skia copy/swizzle 快路仍复制输入 alpha 字节。
- 只改真实 `base_rendering_context_2d.cc` 的 putImageData 转换分支：不透明目标也先复制到目标格式缓冲区，只把实际 source_rect 的 alpha 设为 1，保留 RGB、坐标与调用者 ImageData。同步到 staging；未改 Canvas 扰动算法或 seed 策略。
- 修复后每模式 5 上下文（HTML/main Offscreen/iframe HTML/iframe Offscreen/Worker Offscreen）×72 画布组合，以及 5×48 个定向 opaque 写入案例通过；三模式共 1800 个组合，unsupported=0，失败=0。覆盖尺寸 0/1/7/8/9、17×11、11×17；正负裁剪、越界透明、零尺寸错误、1/4/8 分块、读回不受 transform 影响、重复导出与导出后底图不变；sRGB/P3、unorm8/float16 画布，额外 float32 源转换、负目标坐标、dirty 矩形、源数组不变与 clearRect。全部使用 willReadFrequently:true；默认/GPU-backed Canvas 的同等矩阵仍待补。
- PNG 方法/上下文/重复解码保持严格相等断言，未把浮点原样还原当成通用 PNG 断言。独立读取 672 份 native-path PNG：unorm8 是 PNG8，原始归一化像素与读回完全一致；float16 是 PNG16，P3 带 iCCP。PNG16 原始采样对裁剪至 [0,1] 的 float 读回最大差 `0.00023939825808727555`；createImageBitmap→draw→读回链路在低 alpha 压力输入下最大差 `0.49755859375`。两条链路单独留证，不误称 PNG 只有 8 位、不把解码链路误差算成噪声；完整浮点编解码精度解释仍需本阶段继续核对。

### 当前补丁、产物与入口

- 当前选择 `patches/159-stage231-canvas-opacity-r1/`，705 文件，补丁 SHA256 `db0ab998fffc35f37530790d78809678a740d9588585cc65b7b7a43ce50e5ac4`；fuzz-0 重放、原 apply 保护入口及全部 707 目标的真实/working/manifest 验证通过，无未登记 Chromium/V8 改动。历史 r2/runtime-r2 与失败证据保留。
- 当前产物仍是 `chromium/src/out/TabhouseDev/Chromium.app`，必须保留整个 out/component dylib。主程序 SHA256 仍为 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`；变更在组件库。新清单 `evidence/engine231-canvas-opacity-r1/artifact.json` 为 1009 产物文件、41 输入，SHA256 `087bda388102c62c8c96c42054d19dc64451a241edb8dd5a5f1817b0d3394e85`。独立核验产物/输入/链接、707 源码、Canvas 与 runtime 组件 hash 全通过。
- 新矩阵入口：`bash scripts/run-recorded.sh <标签> python3 scripts/engine231-canvas-matrix.py --label <标签> --artifact evidence/engine231-canvas-opacity-r1/artifact.json`。入口先严格核验已记录产物/输入与选中源码，再启动隔离测试浏览器；使用系统 TMPDIR/mock keychain，所有浏览器正常 exit 0。
- Canvas 最终基线 `evidence/engine231-canvas-canvas-opacity-r1-20261215-143403/`；runtime 基线 `evidence/engine231-runtime-canvas-opacity-r1-20261215-143459/`；宿主基线 `test-runs/engine230-q6AnYm/evidence/engine-smoke-20261215-143548/`。宿主 SOCKS5、MCP/CDP、HTTPS、正常页面、原 Canvas-off 探针与清理通过，生产/真实 Profile 未改。
- `evidence/engine231-canvas-opacity-r1/` 保存 matrix-summary、PNG IHDR/原始采样分析、verify-evidence.py、两仓与 main/V8/挂载快照、67 轮原始退出码台账。测试 fixture/runner/输入快照由每轮 evidence 自带，不能用修改后的脚本冒充旧测试输入。

| 操作 | logs 下目录 | 原始退出码 |
| --- | --- | --- |
| 初始矩阵 | `20261215-142548-engine231-canvas-matrix-native-off.80ryPr` | 2 |
| 明确 opaque 断言的修复前矩阵 | `20261215-142841-engine231-canvas-opacity-before.44dRBm` | 2 |
| 导出与干净重放 | `20261215-143131-engine231-export-opacity-r1.ZLHYb7` | 0 |
| 实际源码 apply 验证 | `20261215-143212-engine231-verify-opacity-r1.FqsMJZ` | 0 |
| GN / 四并发 chrome 增量构建 | `20261215-143212-chromium-gn.33k2Vd` / `20261215-143226-chromium-build.pksIBH` | 0 / 0 |
| 签名与 version 预检 | `20261215-143334-engine231-opacity-sign.Oc5bm6` | 0 |
| 产物清单 | `20261215-143401-engine231-opacity-artifact.Nsm52i` | 0 |
| 修复后扩展矩阵 | `20261215-143402-engine231-canvas-opacity-after.XauvWI` | 0 |
| runtime / 已有测试根 link | `20261215-143458-engine231-opacity-runtime.KjwMN3` / `20261215-143547-engine231-opacity-link.RG18cT` | 0 / 0 |
| 宿主 smoke | `20261215-143548-engine231-opacity-host-smoke.pvMSYe` | 0 |
| 独立原始 PNG 采样检查 | `20261215-143623-engine231-opacity-png-samples.XFMqNA` | 0 |
| 产物、源码及两套运行输入完整核验 | `20261215-143806-engine231-opacity-integrity.GaaijX` | 0 |

### 仍未完成

- 人工请求 15 仍 pending，无新答复。提案仍待确认：仅像素读回/导出微扰，文字度量原生、底图/alpha/越界透明不变；默认关闭、新 Profile 独立 seed、同 Profile 跨上下文/重启稳定；文字/布局及像素读回/导出中位耗时回退上限 5%/15%。自动续接不代表批准。
- 旧 measureText 倍率、Worker/no-window、局部坐标/小块/编码处理次数仍未修；noise-on 不可验收。本文本轮修复仅限正常 opaque 写入，未完成用户要求的全部 Canvas 修复、默认/GPU 路径、噪声多 seed/重启/正常网页与性能检查。
- GPU/硬件声明、完整字体与几何覆盖仍按下一节盲区继续。本轮宿主代码未改；14:15 记录的项目验证仍保留原始失败（pnpm Xray license、Rust dialer），不把它们说成此候选的最终全量通过。最终候选形成后再执行阶段要求的项目验证；完整原生浏览器 E2E 仍缺环境/凭据。
- 未干净重建、未 bit-for-bit、未实测 macOS13。最终 Glint report / #235 prompt 尚未更新，#231 未完成；旧身份观测变化与迁移仍留 #235 由用户决定。

## #231 历史中间候选（2026-12-15 14:15）

### 源码、产物与保护

- Tabhouse 工作树仍为 `/Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine`、分支 `feat/macos-engine-maintenance`、HEAD `bbc7f18fe7b2e5dc32b09fd897872d87f8dc5d53`。原 16 项 tracked diff 与 #230 逐字一致；本轮只更新本档案。format 前后 diff 相同，备份在构建根 `evidence/engine231-project-validation/`。原 main 的 mcp_server/locale 改动未触碰。
- Chromium 仍在 `/Volumes/TabhouseBuild/tabhouse-engine/chromium/src`、同名分支、HEAD `feb46ee808abee961e9321277b70b55697d3f8ad`；V8 仍为 `f2f87d7723b08e31fde6cca9148937ce907309cf`。V8 gni 构建修改保留，无 reset/sync/out 清理。工作树及两卷快照在 `evidence/engine231-runtime-r2/worktrees-and-volumes.txt`。
- 当前选择 `patches/159-stage231-runtime-r2/`，705 文件，复合补丁 SHA256 `d38512d0ca5a79a8f54b56cb839e6e6e20b555295a0f8581cdd050074d0a1af2`。已同步真实源码到 staging，fuzz-0 干净重放 exit 0；原 apply 保护入口验证 exit 0，未绕过或放宽保护。追加 `scripts/verify-stage231-candidate.py` 核对全部 707 个目标（包括恢复原生的 V8 header 和 OfflineAudioContext），实际/working/manifest 一致，两个仓库无未登记变更；`evidence/engine231-runtime-r2/source-verification.json` 保存逐项 hash。
- `inputs/manifest.json`、`evidence/applied-port.json` 和 README 已更新为本候选。历史 `159-buildable-port-r2`、`159-stage231-v8-r1`、`159-stage231-runtime-r1` 与失败对照均保留，禁止覆盖或回套；旧 `engine231-baseline.py` 的 r2 固定 hash 保护仍保留，它不能直接验收当前产物。
- 产物仍为 `chromium/src/out/TabhouseDev/Chromium.app`，必须保留整个 out 和组件 dylib。主程序 SHA256 仍是 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`；修复位于重建的组件库，单看主程序 hash 不能区分候选。完整清单 `evidence/engine231-runtime-r2/artifact.json` 为 1009 文件、39 输入，SHA256 `f7aebb048fb5e046446593ca5f73cb53b97b1cb013d2a28e04e6f94048f86f28`。独立回读核对全部产物、输入、符号链接、707 源码目标以及三模式运行时所有组件 hash 均匹配。未干净重建、未做 bit-for-bit 验证。

### 本轮语义修改与证据

- V8：恢复 addBindings、messageAdded 和 enabled()，main/iframe/命名 isolated world/导航后绑定、context-id 隔离和移除、console/context 事件通过，5/5 原生 inspector 用例通过。详见后面的 13:55 记录。
- UA：`blink/common/user_agent/user_agent_metadata.cc`、其 BUILD 和 `components/embedder_support/user_agent_utils.cc` 现在使用真实 build 版本，在 embedder 统一生成 metadata，移除 navigator/frame fetch 的重复改写。HTTP、main、iframe、Worker 一致为 Chromium/Chrome `159.0.8154.59`；同机 macOS 保留实际 `26.5.2`/arm/64。Chrome 的遗留 brandVersion 不再把 CH 改回 148；Edge 无显式版本时 suffix/CH 用同一 build 版本。显式跨 OS/Edge 自定义版本未做完整一致性认证。
- Audio：恢复 OfflineAudioContext 请求的 sampleRate，避免同时改变 duration 和渲染时基。6 个采样率（3000–384000）、静音、有限值、重复读取、copyFrom/copyToChannel、可写共享数组和正弦信号时序通过。Audio 当前恢复原生，不声称提供 Audio 扰动隐私效果。
- WebGL：静态表原来把 `antialias:false` 的实际无多采样上下文报告为 true；移除该覆盖，直接报告 DrawingBuffer 状态。WebGL1/2 请求、SAMPLES、clear/readPixels、动态 viewport、invalid enum 回归通过。GPU 型号/能力/precision 表尚保留，观察到合成 Apple M2 与本机 M5 不同；只覆盖了记录的参数和正常路径，未穷举最大资源分配、全部 shader/扩展或证明完整硬件一致性。
- clientRects：旧绝对定位豁免使父元素和 top/left=0 子元素坐标不一致；统一同一文档偏移。空 Range 原来被移到非零坐标，现保持全零。父子、Element/Range、隐藏元素、宽高/union 回归通过；原有非空文档微偏移保留，未宣称全部几何 API 等价或重新设计算法。
- 字体：覆盖 Arial、Times New Roman、Courier New、PingFang SC 和从固定 Chromium web_tests 复制的 Ahem.woff；中英、emoji、空文本、下载字体尺寸及 main/Worker 一致。原字体隐藏策略未重写；未覆盖全系统字体、受权限控制的本地字体枚举或所有字体样式。
- 合成配置：隔离宿主新建两份 ephemeral、非 temporary 测试配置，各启动/停止两次；生成 seed 分别为 3429928662、2868457692，默认 canvasNoise=false。保存的 device、main/iframe/Worker 身份、Audio/font/WebGL/rects 在重启后相同，hardwareConcurrency 与配置一致；最后仅删除本轮两份测试配置，API 复核零 Profile。证据 `evidence/engine231-identity-20261215-140811/`；这是已覆盖样本，未证明随机分布或 Canvas noise-on 稳定性。

### 原始验证结果

日志路径均相对 `/Volumes/TabhouseBuild/tabhouse-engine/`，每轮保留 before/console/after。`evidence/engine231-runtime-r2/run-ledger.json` 收录本阶段截至 14:15 的 53 次原始退出结果。

| 验证 | 原始结果与入口 |
| --- | --- |
| UA/Audio 修复后增量重建、签名、三模式回归 | 全部 exit 0：`logs/20261215-135608-chromium-build.DMre5v/`、`logs/20261215-135718-engine231-ua-audio-sign.32UpcF/`、`logs/20261215-135743-engine231-runtime-after-ua-audio.UNhuq4/` |
| 扩展 WebGL/定位/空 Range 修复前 | exit 2：`logs/20261215-140140-engine231-empty-range-before.uUr4hb/`；无 fingerprint 通过，两 seed 各 4 项失败，原断言保留 |
| 当前候选增量重建及签名/version 预检 | exit 0：`logs/20261215-140429-chromium-build.0BY7UF/`、`logs/20261215-140508-engine231-webgl-layout-sign.BXSVrp/` |
| 扩展回归及全组件 hash 复跑 | exit 0：`logs/20261215-140534-engine231-runtime-after-webgl-layout.bd35eB/`、`logs/20261215-140929-engine231-runtime-r2-recorded.CefEh8/`；后者证据 `evidence/engine231-runtime-runtime-r2-recorded-20261215-140929/` |
| 新补丁重放、实际源文件及全部目标核验 | exit 0：`logs/20261215-140700-engine231-export-runtime-r2.jEIOqW/`、`logs/20261215-140756-engine231-verify-runtime-r2.x3RDL3/`、`logs/20261215-140954-engine231-all-target-verification.ztieVT/` |
| 两份合成身份各两次启动/停止 | exit 0：`logs/20261215-140810-engine231-identity-relaunch.PTIJ5c/`；入口 `scripts/engine231-identity-audit.py` |
| 隔离宿主完整冒烟 | exit 0：`logs/20261215-140827-engine231-host-smoke.gffwvv/`；基线 `test-runs/engine230-q6AnYm/evidence/engine-smoke-20261215-140828/`，SOCKS5/MCP/CDP/HTTPS/Canvas-off/清理通过，未重复 open 宿主 |
| 产物清单及独立完整性核验 | exit 0：`logs/20261215-141250-engine231-runtime-r2-artifact.9jbA6j/`、`logs/20261215-141328-engine231-runtime-r2-integrity.GJNA2p/` |
| format/lint | exit 0：`logs/20261215-140916-engine231-format.HkiXwA/`、`logs/20261215-141044-engine231-lint.mempdM/`；未产生新的 tracked 修改 |
| pnpm test | exit 1：`logs/20261215-140503-engine231-pnpm-test.9atIxo/`；仍是既有 Xray portable release license 断言，未改测试或 workflow |
| 隔离 HOME cargo test --lib | exit 101：`logs/20261215-140645-engine231-rust-unit.FSpOqJ/`；2052 passed / 1 dialer 失败 / 6 ignored，未改代理/VPN/TUN |
| 独立补跑 | proxy 25、VPN 15、donut-sync 110、sync-E2E 15 全通过；原始日志依次为 `logs/20261215-141202-engine231-proxy-integration.sXQJQi/`、`logs/20261215-141336-engine231-vpn-integration.R8FXZS/`、`logs/20261215-141230-engine231-donut-sync.d4imR3/`、`logs/20261215-141310-engine231-sync-e2e.lVcvQT/`；两套 AppImage 测试 exit 0 |
| 语法与 whitespace | 新 Python/HTML fixture 语法 exit 0；本轮修改文件和 V8 diff --check exit 0。Chromium 整体 diff --check exit 2，唯一为旧 r2 的 `chrome/browser/ui/pdf/chrome_pdf_document_helper_client.cc:232` 末尾空行，未顺手改无关补丁 |

### 未完成项与下一步

1. 本机请求 15 仍待答复：Canvas 只对像素读回/导出微扰，文字度量保持原生、底图/alpha/越界透明像素不变；默认关闭、新 Profile 独立 seed、同 Profile 跨上下文/重启稳定；文字/布局和像素操作中位耗时回退上限分别 5%/15%。用户确认前不把该提案当已定策略。
2. Canvas 源码尚未修复，旧 measureText 倍率、Worker/no-window、局部坐标/小块/编码处理次数仍在；noise-on 不可验收。确认后继续真实源码的 TextMetrics 与整图/分块/导出修复，覆盖 main/iframe/Worker/Offscreen、裁剪/边界/透明度/色彩空间/多 seed/重启与性能。已有 noise-off 通过和 seed 样本不能替代这些验证。
3. 继续候选级 GPU/硬件/字体/几何检查与正常网页 Canvas 编辑导出及性能；未覆盖项和残余策略明确保留，不以检测站评分、固定 seed 或关闭断言替代正确性。完整原生浏览器 E2E 仍缺原有环境/凭据，未跑。
4. 后续修改仍在同一真实源码，保留 V8 构建修改；再导出新目录、更新 inputs/apply 验证、增量重建、停止测试浏览器后签名并带系统 TMPDIR 验收。当前脚本 `scripts/engine231-runtime-audit.py --label <新标签>` 会保存 fixture、source diff 和全部组件 hash；`scripts/engine231-identity-audit.py` 仅允许零 Profile 的既有隔离根。
5. 本阶段尚未向 Glint 写最终交接 report、未更新 #235 为已具备交付条件，也未代用户完成 #231。全部完成后按 todo help 写十行内 report，再更新 #235 prompt。UA/OS/Audio/antialias/几何及后续 Canvas 的观测变化都会影响旧身份，迁移方案留 #235 由用户决定；本轮未修改真实 Profile、生产 canvasNoise、生产内核或网络设置。

## #231 V8 修复与运行审计（2026-12-15 13:55）

- 当前两仓分支/HEAD 与 #230 相同，宿主仍有原 16 项 tracked 修改；V8 的 `gni/v8.gni` 保留，`src/inspector/v8-runtime-agent-impl.cc` 恢复 addBindings/messageAdded，头文件 enabled() 恢复原生 m_enabled（现已与 HEAD 一致）。备份在 `evidence/engine231-v8-before/`。未提交、未重建工作区、未操作原 main。
- 关闭 watchdog 的采样定位为 KeychainPassword::GetPassword → SecItemCopyMatching 阻塞。独立 runner 漏传宿主已有的 `--use-mock-keychain --password-store=basic`；补齐后所有模式正常退出 0。原失败/采样保留于 `evidence/engine231-runtime-before-20261215-134327/`，日志 `logs/20261215-134327-engine231-runtime-before.pimOYG/` exit 2。未改系统 Keychain 权限、watchdog 或生产超时，不能把该实验入口问题称为内核关闭缺陷。
- 新入口 `scripts/engine231-runtime-audit.py`、`tests/engine231-runtime.html` 在本地 HTTP 下检查 UA/UA-CH、Worker、Audio、简单 WebGL/clientRects 及 CDP 绑定。修复前有效对照 `evidence/engine231-runtime-before-isolated-20261215-134611/`，日志 `logs/20261215-134611-engine231-runtime-before-isolated.GpXk93/` exit 2：UA159/CH148，sampleRate 偏移，以及 iframe/导航后绑定和 console 事件缺失。
- V8 重建 GN exit 0：`logs/20261215-134726-chromium-gn.WdgjEh/`；chrome 131 步 exit 0：`logs/20261215-134740-chromium-build.Uw8t1A/`；签名/预检 exit 0：`logs/20261215-134859-engine231-v8-sign-and-preflight.e0OYrq/`。命令沿用 build-engine.sh 和 run-recorded.sh；sign 显式传系统 TMPDIR。
- 修复后 `evidence/engine231-runtime-after-v8-20261215-134935/`、`logs/20261215-134935-engine231-runtime-after-v8.D2HlXv/` 整体仍 exit 2（UA/Audio 未修）。无 fingerprint、seed1、u32max 的 CDP console、main/iframe/导航、命名 isolated world 绑定、context-id 隔离、removeBinding 均通过，浏览器全部 exit 0；简单 WebGL clear/readPixels 与 clientRects 用例通过不等于全面正确。
- inspector-test 增量构建 exit 0：`logs/20261215-135104-engine231-v8-inspector-build.2nWLCb/`；5/5 原生测试通过、exit 0：`logs/20261215-135115-engine231-v8-inspector-tests.wHPgEc/`。测试为 runtime/add-binding、console-methods、console-message-before-enable、console-api-repeated-in-console 及 sessions/runtime-console-api-called。
- V8 两文件已同步到 staging，导出 `patches/159-stage231-v8-r1/`：706 文件，SHA256 `57c34952154dd660952f1c31a4aa144e523feef7612f3bc640ab6e55bb7bc786`，干净重放 exit 0（`logs/20261215-134916-engine231-export-v8-port.LGf7Ee/`）。这是 V8 局部修复，非交付候选；inputs/manifest.json、README 和 applied-port 暂仍指向历史 r2，下一步须更新后验证真实源码，不得对已改源码直接套旧 apply。
- 待用户确认的提案：Canvas 仅像素读回/导出微扰，文字/布局保持原生、底图和 alpha 不变；默认关闭、仅合成测试开启；新 Profile 独立 seed、同 Profile 跨上下文和重启稳定；文字/布局中位耗时回退≤5%、Canvas 读回/导出≤15%。请求 15 尚未答复，不将自动续接视为批准。其间继续独立 UA/Audio 正确性修复。

## #231 开工核对与修复前证据（2026-12-15）

- 前置：`glint map --project Tabhouse --feature "自维护Mac内核首版"`、`glint todo show 230`、`glint todo show 231` 显示 #230 `closed: 2026-12-15 13:26`、#231 `started: 2026-12-15 13:26`。已读两处 AGENTS、protocol-dev/task-dossier 及项目/调试指南，权威档案仍是当前 worktree 的本文件；未创建工作区、分支、子任务或验收票。
- Tabhouse 仍在 `feat/macos-engine-maintenance` / `bbc7f18fe7b2e5dc32b09fd897872d87f8dc5d53`，16 项 tracked 改动与 #230 一致；原 main 的 mcp_server 和 11 个 locale 改动保留且未触碰。Chromium 同名分支 / `feb46ee808abee961e9321277b70b55697d3f8ad`，677 项 tracked 修改保留；V8 为 detached HEAD `f2f87d7723b08e31fde6cca9148937ce907309cf`，3 项修改保留。
- `/Volumes/My PSSD` 与 `/Volumes/TabhouseBuild` 已挂载，分别约 598 GiB / 449 GiB 可用，无活动构建。隔离宿主 PID 74706 仍运行，每轮 API 核对都为零 Profile；未重复 open，也未调用生产宿主。测试始终使用 `getconf DARWIN_USER_TEMP_DIR` 的系统 TMPDIR。
- 三次运行前均重新核验 r2 的 707 个目标文件与已记录 after hash 一致；主程序 SHA256 仍为 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`。源码尚未变更，后续修复后不能继续把这个脚本的 r2 固定断言当作候选校验，需要为新候选登记实际 manifest/hash。
- 新增本地复现入口为构建根 `scripts/engine231-baseline.py`、`tests/engine231-text.html`；沿用原 `scripts/canvas-baseline.py` 与原 probe，不修改 #230 探针/PNG/JSON。原探针的 changedFromWritten 等零差异断言用于这次修复前对照；最终 noise-on 验收需按用户确认的微扰策略设置单独断言，不能把有意的微扰当作缺陷，也不能把分块/导出错误过滤掉。

### 当前对照和退出码

完整有窗口对照：`evidence/engine231-start-20261215-133634/`，日志 `logs/20261215-133634-engine231-headed-failure-baseline.Jr8OSj/`，命令为 `bash scripts/run-recorded.sh engine231-headed-failure-baseline python3 scripts/engine231-baseline.py`，原始 exit 2。目录中保存 runner/fixture/原探针副本、两仓与 V8 的 HEAD/status/diff、每模式启动参数、浏览器日志、原探针 JSON/PNG、全部文字度量值和失败列表。

| 对照模式 | 主线程 / Offscreen / iframe 宽度 | Worker 宽度 | 分块/整图差异通道数 | PNG/Blob 差异通道数 | 文字用例失败数 |
| --- | --- | --- | --- | --- | --- |
| 同一 r2 二进制，无 `--fingerprint` | 95.15625 | 95.15625 | 0 | 0 | 0 |
| seed=1、`--disable-spoofing=canvas` | 95.15625 | 95.15625 | 0 | 0 | 0 |
| seed=1、Canvas 开启 | 0.00035996227633727394 | 95.15625 | 12 | 12 | 35 |
| seed=230231、Canvas 开启 | 0.00012209662317496324 | 95.15625 | 13 | 13 | 35 |

- “无 fingerprint”仅是同一补丁二进制中相关原生分支的对照，未声称是干净无补丁构建；原生参照的覆盖解释仍需在最终验收中保留。此轮覆盖空文本、空格、中英文字、默认可用 TextMetrics 字段以及 main/iframe/main-Offscreen/Worker；未覆盖扩展 TextMetrics、不同字体样式、跨 origin、完整裁剪/色彩空间/透明度及性能。
- `ExtendedTextMetrics` 默认未启用（emHeight、getIndexFromOffset/getSelectionRects/getActualBoundingBox/getTextClusters 不暴露）。首次自写 fixture 错把未暴露字段当作 nonfinite，已依据当前 IDL 改为记录 feature availability 并检查各上下文一致；没有改浏览器开关、过滤真实的数值或上下文错误。首次日志 `logs/20261215-133203-engine231-original-failure-baseline.YHJKbD/`、证据 `evidence/engine231-start-20261215-133203/` 保留；修正后的 headless 对照为 `logs/20261215-133418-engine231-original-failure-baseline-v2.xiStYz/`、`evidence/engine231-start-20261215-133418/`，均 exit 2。
- 三轮所有模式通过 CDP `Browser.close` 后浏览器原始退出码均为 2，日志有 `Teardown watchdog expired; recording dump and terminating.`；headless 和有窗口都重现，无 fingerprint 和 canvas-off 也重现。当前不归因于 Canvas，也不宣称正常退出通过；需用最小生命周期复现、关闭时采样定位。不得用 `--test-type`、延长/关掉 watchdog 或忽略退出码消除失败。最终所有本轮 Chromium 进程均已退出，仅隔离宿主保持运行，API 为零 Profile。
- 新 runner 的 Python AST 与 HTML 脚本的 Node VM 语法检查均 exit 0，日志分别为 `logs/20261215-134043-engine231-fixture-syntax.yfKPme/`、`logs/20261215-134043-engine231-browser-fixture-syntax.ZrKU1d/`；宿主工作树 `git diff --check` exit 0。这些检查不代替运行语义、内核重建或项目全量验收。

### 已确认的代码事实与下一步

- `BaseRenderingContext2D::measureText` 计算约 ±0.000005 的 noise_x，直接传给 `TextMetrics::Shuffle` 乘上原值，解释当前宽度缩小；Offscreen 分支要求 `LocalDOMWindow`，Worker 不经过同一逻辑。`TextMetrics` 保留的 ShapedText 又用于扩展 API，简单将倍率改为 1+epsilon 尚不足以证明完整语义一致。
- `StaticBitmapImage::ShuffleSubchannelColorData` 用返回 buffer 尺寸减 srcX/srcY，读取子块又以局部坐标哈希，并跳过小于 8 的块；分块不一致已运行复现。负坐标可能扩大循环边界，当前未在 noise-on 下运行危险裁剪样本。`ImageDataBuffer::EncodeImage` 直接改 pixmap，HTML `toDataURL` 另有预处理副本路径；toBlob/convertToBlob 与色彩空间、stride、透明度、次数需继续逐项实验，不凭源码推断全部根因。
- `fingerprint_data.h` 的 Chromium/Edge 版本表仍为 148；UA helper 使用 signed `StringToInt` 接收宿主生成的 u32 seed。V8 `addBindings` 仍为 no-op，`messageAdded` 也抑制运行时消息。尚未完成这些项的运行对照或修复，后续在同一 #231 中处理。
- 待用户确认的提案：Canvas 扰动只作用像素读回/导出，文字度量与布局保留原生语义，不修改底图、alpha/越界透明像素；新建 Profile 与生产默认仍关闭，仅合成测试显式开启；每个新 Profile 独立 seed，同 Profile 跨上下文/重启稳定，本轮不按站点/会话轮换；同机多轮中位数暂定文字/布局回退 ≤5%、Canvas 读回/导出 ≤15%，超限定位后交接。用户尚未确认，不得把提案写成既定策略。已弹本机确认窗口（request_id 15）。
- 后续顺序仍是文字语义 → 像素/导出 → 其他 API/参数/seed → 同候选构建/签名/Tabhouse 合成配置与性能回归 → 新补丁与 provenance → 项目验证 → 更新同档案和 #235 真实提示词并交用户验收。本轮未重建、未跑项目全量测试、未更改 r2/inputs 选择、未调用 `glint todo report` 或更新 #235；本阶段未完成。

## 历史暂停点（2026-12-15 11:26，已恢复并完成构建）

以下保留暂停时的事实，当前入口以「最小交接包」及「#230 最终验证与复跑」为准。

- 当前构建停止于本轮 `15663/22095`，不代表整体工时百分比；`logs/20261215-102811-chromium-build.7ZtxBO/after.txt` 记录 `exit_code=2`、`finished_at=2026-12-15T11:26:51+0800`，console记录 `real 3519.85` 秒。专用tmux的build pane已退出，资源监控进程组已停止。
- 本轮完成字体、Style引用、Canvas分配API、timezone命名空间和Blink component链接适配，相关回归结果在后文；没有修复#231的指纹算法。最终复合补丁仍需重新导出、干净重放和核验provenance。
- 11:27:47完成正常卸载：`sync` exit 0，`hdiutil detach /Volumes/TabhouseBuild` exit 0（disk10 ejected），`diskutil eject /dev/disk8` exit 0；随后mount中已无TabhouseBuild和My PSSD。日志位于内置盘 `/Users/longshun/Library/Logs/TabhouseEngine230/pause-20261215-112651.log`。未强制卸载、未删除源码或out、未修改生产配置。
- 用户再次明确继续后：接回外接盘，执行 `hdiutil attach -nobrowse '/Volumes/My PSSD/tabhouse-engine/TabhouseBuild.sparsebundle'`；确认没有旧构建，再从 `/Volumes/TabhouseBuild/tabhouse-engine` 执行 `bash scripts/build-engine.sh`（可复用专用tmux）。沿现有out增量续编；不要重新同步、reset源码、删除out或重跑旧apply入口。
- 继续使用 `/Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine`、`feat/macos-engine-maintenance`；保留当前所有未提交改动。#230尚未交接，不更新#231为可开工。

## 从哪里开始

**一条主线，按 #230 → #231 → #235 推进。首次只安排 #230。** 每条待办对应一个能交接的开发成果；实现和对应测试在本阶段完成。按上下文边界换会话，代码沿同一开发分支持续推进。

| 顺序 | 待办与本阶段工作 | 输入 | 交接时实际得到什么 | 明确留给后面 |
| --- | --- | --- | --- | --- |
| 1 | #230 编出新版 Mac 内核，让 Tabhouse 测试配置跑起来 | 已有 Tabhouse、审计和 Canvas 探针；开头确认机器、仓库、预算与系统支持 | 可修改源码、锁定构建流程、可运行开发包、基本功能与噪声关闭的测试基线、真实目录与分支记录 | 指纹完整修复；正式安装渠道、签名公证和数据迁移 |
| 2 | #231 修好指纹补丁，交付验证过的内核 | #230 的同一份源码、构建环境、开发产物和基线 | Canvas 文字/像素问题修复；与本次有关的参数、其他 API 和 seed 一致性检查及必要修复；同 revision 的补丁、测试和产物 | 产品级安装更新与现有数据的安全迁移 |
| 3 | #235 接入安全安装升级，交付可回滚首版 | #231 的修复版内核及其测试/身份约束 | 签名与来源校验、自有版本接入、可靠安装、合成 Profile 备份迁移回滚；接入中的隔离/兼容缺陷修复、整合验证和维护说明 | 未授权的正式发布、真实账号迁移与生产开关变更 |

前置有实际工程依赖：第二阶段必须有可改、可编、可跑的内核；第三阶段必须明确要装的是哪份已修复产物。Glint 已用 `after` 串成同一功能下的三个阶段。关键前置被放弃、只写了方案或缺少必要验证时，下一阶段不能据此当作通过。

## 每个终端的工作范围

- **第一阶段终端**聚焦源码、工具链、构建和开发态启动。资源选择在开头确认后继续做，不另立决策任务；耗时构建保留日志路径和必要摘要，不把整个日志塞进后续提示词。
- **第二阶段终端**沿已有环境，按“文字度量 → 像素读回/导出 → 参数与其他 API、seed”处理。每项修完立即验证，共享一套补丁和测试基线，不拆成各自漂移的工程。
- **第三阶段终端**按“可信产物与安装 → 数据升级/回滚 → 接入缺陷修复及整合回归”实现。它负责新的安装升级能力，前两阶段的未完成测试仍由原阶段补齐。
- 单阶段上下文将满时，写下面的交接包，然后在新会话继续同一待办。只有出现新的、独立可交付的问题且用户认可时才再分阶段；不因换会话就增加待办，也不把测试丢到另一张验收票。
- 后续阶段提示词是开工前的范围约定；上一个阶段完成后，必须根据实际目录、补丁和产物改写下一阶段提示词。

## workflow、工作目录与 Git 分支

**首版默认顺序开发，一套集成工作目录贯穿三个阶段。** Tabhouse 使用一条专用开发分支；内核如果在独立仓库，再使用该仓库的一条对应分支。两个仓库的分支与提交分别记录，不把跨仓库描述成一个 Git 分支。

Glint 当前代码的待办开工路径在 `Backlog.swift` 的 `start`/`startPair`，按 `item.project` 创建工作区；`WorkspaceStore.controlCreateWorkspace` 使用传入的 cwd。新终端不负责替本计划选择或继承 Git 分支，所以每阶段开工都要核对下面的交接记录与实际 `git status`、当前分支和提交。

第一阶段先识别已有工作树与无关未提交改动，再确定适合本任务的目录和开发分支。后续阶段明确进入该目录，不能从默认 `main` 重新做，也不每阶段另起隔离分支。若采用工作树，只建立或复用这一套顺序集成目录；用户已有工作区不重置、不删除、不覆盖。

**并行规则：**

| 工作情况 | 当前安排 | 是否另开分支 |
| --- | --- | --- |
| 编译/下载期间准备探针、合成数据、兼容清单或整理日志 | 在本阶段内穿插完成，不增加阶段票 | 不需要 |
| Canvas、设备参数、seed 等共享补丁与生成代码的修改 | 一个写入者顺序处理，复用同一内核和测试结果 | 不需要 |
| 真正安排多个 Agent 同时改互不重叠的代码 | 当前未安排；先明确写入范围、输入版本和集成责任，确认确有收益再执行 | 同一 workflow 可以协调，但各写入者需隔离工作树/分支，不能共享可变目录同时写 |

“可以同时做”不等于“应拆成多个任务”。目前没有充分证据证明多分支开发能缩短主线，默认不承担额外的合并和环境重复成本。

## 最小交接包

这张表由正在开发的阶段更新，只保留恢复工作需要的事实；详细状态和交接提示词仍在 Glint。准备工作不等于阶段完成。

| 字段 | 当前记录 |
| --- | --- |
| 当前阶段与已完成边界 | #230 已由用户完成，#231 在 2026-12-15 13:26 开工；本节仍登记继承的 r2 产物和环境，当前修复前对照及待确认策略见文件开头 #231 记录。尚无修复版内核；全量项目测试保留下面列明的失败和未跑项 |
| Tabhouse 工作目录、分支、提交 | `../tabhouse-macos-engine`；`feat/macos-engine-maintenance`；起点 `bbc7f18fe7b2e5dc32b09fd897872d87f8dc5d53`，本阶段尚未提交 |
| 内核仓库目录、分支、上游 revision、补丁 revision | `/Volumes/TabhouseBuild/tabhouse-engine/chromium/src`，分支 `feat/macos-engine-maintenance`；Chromium `159.0.8154.59` / `feb46ee808abee961e9321277b70b55697d3f8ad`；V8 `f2f87d7723b08e31fde6cca9148937ce907309cf`（嵌套仓库3项未提交改动）；指纹输入148 / `13b89eae304123f0710f2d33fd0816a2f61d7ffc`；选用 `patches/159-buildable-port-r2/`，SHA256 `2b81a9660d00373ceda95f1959a41041025c657dfdb1038e9fe270d69a5023bd`，707目标hash匹配；root有677项tracked和21项新增源码，均在manifest覆盖内。旧r1及初始704文件补丁仅作历史证据 |
| 工作树改动及不可覆盖的已有代码 | 原 `../tabhouse` 的 `main` 保持不动：`src-tauri/src/mcp_server.rs`、11 个 locale JSON 有用户改动，本档案原件未跟踪；本分支新增downloader/registry、错误翻译、wayfern_manager开发版本协议覆盖及回归测试，没有带入原工作树的改动；未提交 |
| 构建命令、工具链/参数、恢复命令 | 本机M5 / 16 GiB / macOS26.5.2 / Xcode与SDK26.5；构建根运行 `bash scripts/build-engine.sh`，保留 `chromium/src/out/TabhouseDev/args.gn`（SHA256 `4018a2e84744d9273e8c8b022da73d3d53c550e4fac7554edcc831f7fa79dcb1`）；GN2616/Ninja1.12.1/clang24和Chromium自带Rust见 `evidence/last-build-toolchain.txt`；component、非official、symbol0、无LTO/remoteexec/Siso、四并发单link。专用tmux build pane已exit0，无活动编译。后续修改前停止本任务测试浏览器，不重同步、不覆盖源码、不删除out |
| 内核产物路径、版本、架构、校验值 | `chromium/src/out/TabhouseDev/Chromium.app`，159.0.8154.59 / arm64 / minos13.0 / sdk26.5；签名后主程序SHA256 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`。必须保留完整out与外部component dylib，不能仅拷app分发。1009文件/5符号链接清单在 `evidence/handoff-20261215/artifact.json`，清单SHA256 `b2c9e5631ba2e3693ded5a8191eea4a15f27de7120816425228a9e51221b4b91` |
| 验证命令、结果、环境与证据路径 | 详见下一节；`logs/*/before.txt`记录实际命令和环境，`console.log`保留输出与time统计，`after.txt`保留原始退出码。两轮新内核冒烟exit0；最终Canvas JSON/PNG在 `test-runs/engine230-q6AnYm/evidence/engine-smoke-20261215-130443/canvas-disabled/`；最终pnpm exit1，Rust exit101（2052通过/1失败/6忽略）。现有out增量复跑exit0/no work；干净重建和bit-for-bit未验证 |
| 下一阶段入口、已知限制和待决定项 | 用户验收#230并安排#231后，继续本表两仓与分支，先读构建根README、inputs/manifest.json、r2 PORTING.md及最终Canvas基线。原探针保留在相邻 `../claude-env/dmit-tabhouse/evidence/canvas-audit-2026-12-14/`，构建根副本位于 `evidence/canvas-input/probe.html`。#231需确认扰动作用域、默认值与seed稳定性；不开启生产Canvas，不迁移真实Profile |

交接顺序：记录上述事实 → 用 `glint todo report 当前编号 --file ...` 写小结 → 用 `glint todo prompt 后继编号 --file ...` 更新真实入口 → 交给用户验收。普通 Agent 不代用户标完成。后继会话先核对前置验收和交接包，再执行本阶段范围。

## #230 最终验证与复跑（2026-12-15）

以下路径除特别说明外，相对 `/Volumes/TabhouseBuild/tabhouse-engine`。完整输入仓库revision、许可、产物/脚本哈希见 `inputs/manifest.json`、`licenses/`、`evidence/handoff-20261215/artifact.json`；宿主未提交代码补丁为 `evidence/handoff-20261215/tabhouse-source.patch`（SHA256 `eb05739ce9924d81afbf1414ea3c85197a80961ea7efe5f4e967b62f12d2ff6b`），两仓状态快照为同目录 `worktree-status.txt`。这些记录不代替Git提交；本阶段无新增提交。源码/配置仍在原工作目录，可继续修改。

| 实际验证 | 原始结果与日志目录 |
| --- | --- |
| 707文件r2补丁干净重放及真实源码核验 | 均exit0：`logs/20261215-125518-export-buildable-port-r2.Is8DG0/`、`logs/20261215-125610-verify-buildable-port-r2.vb6OIY/` |
| 完整chrome目标 | exit0，最后818步41.63秒：`logs/20261215-125533-chromium-build.nMVWft/`；时间仅为最后一次增量收尾 |
| 沿原入口复跑GN/Ninja | 均exit0：`logs/20261215-125637-chromium-gn.pfZHxr/`、`logs/20261215-125650-chromium-build.VcKm2P/`；Ninja 15.80秒，no work。未清空out重建 |
| 本地ad-hoc签名、严格校验及version预检 | exit0，47.23秒：`logs/20261215-130321-engine-sign-and-preflight.HgbwfD/`；10 bundles/537 Mach-O，系统安全机制不变 |
| Tabhouse启动、SOCKS5 CONNECT、表单/点击/storage/cookie、MCP感知fallback/输入/点击/导航/后退、CDP前进、HTTPS、Canvas、正常退出清理 | 两轮exit0：`logs/20261215-130227-engine-runtime-smoke-retry.miCy2F/`、`logs/20261215-130442-engine-runtime-smoke-final.QA1GhO/`；最终轮18.05秒，Browser为Chrome/159.0.8154.59 |
| 宿主API/MCP与零临时Profile复核 | exit0：`logs/20261215-130501-post-engine-host-api-mcp.EKFwZG/`；仅隔离宿主仍运行，测试浏览器及对应代理已退出 |
| 源码/输入/产物哈希清单生成 | exit0：`logs/20261215-131202-final-artifact-inventory.MMKJ9M/`；1009文件哈希总字节995402271，含运行依赖，不含全部构建中间产物 |
| 交接清单独立回读 | exit0：`logs/20261215-131524-final-handoff-integrity.JdcUpw/`；重新计算全部产物/输入hash、符号链接及宿主diff，核验严格签名、Canvas结果和git diff --check，均匹配 |
| 最终 `pnpm test` | exit1：`logs/20261215-130648-final-pnpm-test.EwcEyD/`；`src-tauri/download-xray.test.mjs:80`的portable license断言失败；测试及release workflow与起点一致，本任务未改 |
| 最终隔离HOME `cargo test --lib` | exit101：`logs/20261215-130702-final-rust-unit.m0lwY8/`；2052通过/1失败/6忽略，失败为 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`；与项目已记录TUN现象一致，未改变网络或跳过测试 |
| format/lint与独立补跑 | `pnpm format`、`pnpm lint`均exit0：`logs/20261215-004559-dev-contract-format.lgMAPy/`、`logs/20261215-004701-dev-contract-lint.yKiOOH/`。70 manager、25 proxy、15 VPN integration、110 donut-sync、15 sync-E2E及AppImage两套均通过，原始日志见历史验证表；不代表真实VPN连接实测。原生完整浏览器E2E缺环境/凭据未跑 |

Canvas探针沿用原文件，SHA256 `b9f755e1019fc8cb492fb8d370eb74ef5f8b0b06e1e72501d2bc89dada855eee`。关闭噪声的主线程、OffscreenCanvas、Worker宽度均为95.15625，空文本为0；像素修改、重复读取、分块/整图、编码后、PNG/Blob差异均为0，repeatUrlEqual=true，pixelHash=`c20daad8`，failures为空。原始JSON和两份PNG见表中最终基线路径。这只证明噪声关闭的已覆盖基线；#231的噪声开启、iframe和完整语义对照仍待实施。

### 重跑入口与恢复

外接盘接回后，确认未挂载再执行 `hdiutil attach -nobrowse '/Volumes/My PSSD/tabhouse-engine/TabhouseBuild.sparsebundle'`。确认没有第二个构建，也没有本任务浏览器正在使用待签名产物。然后按顺序执行：

```bash
cd /Volumes/TabhouseBuild/tabhouse-engine
bash scripts/build-engine.sh
bash scripts/run-recorded.sh engine-sign-and-preflight python3 scripts/sign-engine-dev.py
bash scripts/run-recorded.sh link-development-engine python3 scripts/link-dev-engine.py --test-root /Volumes/TabhouseBuild/tabhouse-engine/test-runs/engine230-q6AnYm
bash scripts/open-tabhouse-dev.sh
bash scripts/run-recorded.sh engine-runtime-smoke python3 scripts/engine-smoke.py --test-root /Volumes/TabhouseBuild/tabhouse-engine/test-runs/engine230-q6AnYm
```

宿主已在运行时跳过open，不能重复启动同一测试根。host-only复核命令为 `bash scripts/run-recorded.sh host-api-mcp node scripts/check-local-api.mjs /Volumes/TabhouseBuild/tabhouse-engine/test-runs/engine230-q6AnYm`。测试根中的token/vault不输出、不入Git。宿主只从打包debug app启动，保持系统TMPDIR，禁止用tauri dev或继承外接映像TMPDIR。

源文件改在真实 `chromium/src`，包括嵌套V8；编译成功后将改动同步至 `porting/159-first-pass/working/`，新增文件需要对应pristine与targets记录，再用 `scripts/export-port.py`导出新目录、更新inputs选择并核验。不要覆盖r2历史包，也不要把旧导出重新应用在修改后的源码上。`apply-ported-source.py`会拒绝混合/未知状态，不能用reset消除这个保护。

宿主测试命令必须从正确目录运行；全量pnpm在Tabhouse工作树根，Rust在其src-tauri目录：

```bash
cd /Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine
bash /Volumes/TabhouseBuild/tabhouse-engine/scripts/run-recorded.sh final-pnpm-test pnpm test
cd src-tauri
bash /Volumes/TabhouseBuild/tabhouse-engine/scripts/run-recorded.sh final-rust-unit env -u DONUTBROWSER_DATA_ROOT -u DONUTBROWSER_DATA_DIR -u DONUTBROWSER_CACHE_DIR HOME=/Volumes/TabhouseBuild/tabhouse-engine/test-runs/rust-tests-home RUSTUP_HOME=/Users/longshun/.rustup CARGO_HOME=/Users/longshun/.cargo cargo test --lib
```

### 耗时、资源与剩余边界

- 运行台账 `evidence/handoff-20261215/run-ledger.json` 保存135次已记录命令的原始退出码、起止时间、耗时、time RSS与日志路径；失败和用户中断均保留。18次Chromium构建/对象链接回归累计17566.12秒（约4小时53分钟）；含失败、增量重编，不含下载/停机/调查时间，不能当作一次干净构建成本。
- 16GiB机器的离散资源采样在 `evidence/build-resource-samples.log`：整机free 29%–61%，swap已用3145.75–6796.94 MiB；包含其他应用，不是编译器独占峰值。time最大RSS不等于所有并发进程总峰值。最终磁盘实测exit0：`logs/20261215-131224-final-disk-footprint.WmTfMV/`；out约6.25GiB，整个构建卷已用50.4GiB/可用449.2GiB，物理外接盘可用597.7GiB。APFS分配统计与du逻辑大小口径不同。
- 首次Tabhouse冷加载超过90秒CDP窗口，exit1：`logs/20261215-125910-engine-runtime-smoke.eYinEc/`。`evidence/first-engine-launch-sample.txt`显示dyld正在登记动态库签名；签名入口已加入600秒有界version预检，随后两轮启动通过。未重置系统缓存重新测冷启动，未扩大生产超时。
- SDK26.5已在本机完成编译运行；minos13.0只核对Mach-O声明，未在macOS13实机跑。component dylib有非阻塞 `ANGLESwapCGLLayer`重复ObjC类警告。历史一次APFS error999的根因未确定，两卷verifyVolume已通过，本轮未重现；不能据此保证硬件无故障。
- 保留measureText倍率、Worker、读回坐标等旧Canvas问题，以及V8 `addBindings` no-op和148 UA表，交#231；未宣称指纹完整正确或不可关联。正式清单、可靠安装更新、签名公证、Profile迁移回滚交#235。
- 本地许可副本、来源revision/hash及构建生成的第三方credits保留于 `licenses/`；个人/内部3–4人边界不等于已获准公开发布。本产物无正式签名公证，整个out是后续开发环境的一部分。

## 原问题和维护内容放在哪里

| 原问题/维护项 | 负责阶段 | 完成方式 |
| --- | --- | --- |
| Mac 上游包滞后；自己可编译、可跟进版本 | #230 | 开工重查官方常规 Stable，锁定输入，跑出开发产物；不默认强制双基线编译 |
| Canvas 文字倍率、Worker、分块/导出差异 | #231 | 本阶段复现、修补丁、重建并回归；不得仅换 seed |
| UA/UA-CH、设备组合、其他指纹 API、seed | #231 | 沿同一候选检查，修实际发现的相关缺陷；无缺陷项给覆盖证据 |
| 签名公证、可信来源、自有渠道、可靠安装 | #235 | 实现后测试来源失配、损坏包、中断、低磁盘等失败路径 |
| Profile 数据和身份；网络与存储隔离 | #235 | 在安全接入中实现备份迁移回滚，故障注入并修复发现的边界问题 |
| 扩展、MCP/CDP、权限和日常网页兼容 | #230 基本可用；#235 产品级接入 | 各阶段验证自身范围；引入回归的改动负责修复，最终候选重跑受影响用例 |
| 安全更新和紧急漏洞响应 | #235 随首版交付 | 每周检查、重要公告及时评估；确认负责人、时限、停止升级与恢复流程 |
| 每版回归、证书/凭据到期、补丁债务与构建成本 | #235 随首版交付 | 每版回归、每月巡检和复盘；凭据只登记非敏感元数据，提醒阈值实施时确认 |
| 故障诊断与维护交接 | 每阶段记录；#235 整理首版手册 | 脱敏最小复现、输入版本、产物和恢复入口；不另建空的维护票 |

## 边界与证据

- 保留 Tabhouse，当前目标为 macOS Apple Silicon；最低系统和真实分发支持范围在 #230 确认。当前项目文档中系统底线与实际组件要求的差异要核对，不擅自扩大支持。
- 正式配置保持 `canvasNoise: false`；不更改现有账号 seed、Profile 数据、代理、VPN/TUN 或系统网络。测试使用独立临时配置和合成数据。
- 推送、发布、真实 Profile 迁移和生产开关分别需要明确授权。凭据用 Secret Once；公开仓库与报告不包含 Cookie、私钥、个人地址或未脱敏账号数据。
- “生产可用”按语义、稳定性、隔离、兼容和可恢复性验证；检测站只提供补充观测，不承诺平台无法关联或账号安全。
- 每阶段按相关仓库规则运行必要验证；Tabhouse 代码遵守项目 `pnpm test` 等要求。缺环境、未跑项与失败均如实记录，不能把阶段交接视作豁免测试。

以下路径按 Tabhouse 根目录解析，`../claude-env/` 是相邻本地仓库，未复制进公开仓库：

- `00_debug-notes/research/2026-12-14-网络环境隔离调研.md`：已有调研，原 #176 保持搁置。
- `../claude-env/handoff/tabhouse-audit-2026-12-14.md`：Canvas 已知问题、版本快照和结论边界。
- `../claude-env/dmit-tabhouse/evidence/canvas-audit-2026-12-14/`：探针、运行器、原始结果和版本快照。
- `../claude-env/dmit-tabhouse/evidence/turnstile-control.txt`：有限历史对照，不能据此确定 Cloudflare 私有模型的具体命中项。

## 规划记录

### #230 资源与执行记录

- 2026-12-14：用户明确使用范围为个人及内部三四人，接受独立目录方案和本机配合外接盘构建；未授权采购、付费 CI、远程建仓、推送或发布。按已提出方案采用 macOS 13.0 开发部署下限；实际可验证环境仅本机 macOS 26.5.2，不宣称已在 13 上实测。
- 外接盘清理完成后可用约 696.9 GB。构建数据放在 `/Volumes/My PSSD/tabhouse-engine/TabhouseBuild.sparsebundle`，这是新建、按需增长、上限 500 GiB 的 APFS 映像；挂载为无空格路径 `/Volumes/TabhouseBuild`。原外接卷名、分区、素材库和网站文件不改动。重新挂载：`hdiutil attach -nobrowse '/Volumes/My PSSD/tabhouse-engine/TabhouseBuild.sparsebundle'`。
- 2026-12-14 官方核对：常规 Stable 为 159，macOS arm64 采用 `159.0.8154.59`；`160.0.8195.19/.20` 属于 Early Stable，不选为本轮目标。目标源码的 `mac_sdk.gni` 声明部署下限 13.0、官方 SDK 27.0；本机 SDK 26.5 的开发构建兼容性尚待验证。
- 指纹上游 `150.0.7871.186` 标签 `698a1002bd54c021ac2001cc6298bbc45826dcbb` 实际只有 README、许可和图片，没有补丁；可用补丁来自 148 源码分支。只把旧补丁移植到选定新源码，不把 148 当当前 Stable，也不另编旧包。
- Chromium 克隆使用 `git clone --depth 1 --single-branch --branch 159.0.8154.59 https://chromium.googlesource.com/chromium/src.git /Volumes/TabhouseBuild/tabhouse-engine/chromium/src`；原始退出码、耗时和资源输出写入 `logs/chromium-clone.status` / `logs/chromium-clone.log`。完成后必须核对 revision，再建立内核专用分支；未完成的下载不可直接重复克隆到同一目录。

### #230 2026-12-14 晚间续接

- 22:39：googlesource 克隆运行约 8 分钟仅收到 7.9 MiB，主动终止，原始退出码 `143` 已保留。先用 `git ls-remote` 确认 Chromium 官方 GitHub 镜像同名 tag 指向同一 `feb46ee…`，再改从 `https://github.com/chromium/chromium.git` shallow clone；不是换版本。该次日志在 `logs/20261214-224002-chromium-clone-mirror.vmnyRS/`。脚本成功后才核对 revision、创建内核分支、把 origin 读地址改回 googlesource，并禁用 push。
- 已排队依赖同步：等待本次克隆进程结束、确认内核处于预定分支，再运行 `bash /Volumes/TabhouseBuild/tabhouse-engine/scripts/sync-source.sh`。该脚本执行 `gclient sync --nohooks --no-history --shallow --jobs 2 --revision src@feb46ee808abee961e9321277b70b55697d3f8ad`，成功后执行 `gclient runhooks`，保存 `evidence/gclient-sync.json` 与实际依赖 revisions。未完成的克隆/同步不可重复启动；失败后先查各日志的 `after.txt`。
- 新输入：ungoogled `159.0.8154.58-1` / `a0d83e70ad876025e7727266318c9e8d23b98a3b`；macOS 参考仓库 `159.0.8154.58-1.1` / `74f46527e541c176e5237e8e7069c954211f4ec6`。159.58 补丁对 159.59 的适配仍未执行；macOS 仓库只作为参考，不能照搬其发行工具链和优化参数。输入记录在 `inputs/manifest.json`；许可副本在 `licenses/`；补丁及 Tabhouse lockfile 哈希在 `evidence/`。
- `pnpm --store-dir /Volumes/TabhouseBuild/tabhouse-engine/cache/pnpm-store install --frozen-lockfile` 退出 `0`：`logs/20261214-223854-pnpm-install.OfcAVy/`。仅新 worktree 的 `src-tauri/target` 和 `donut-sync/target` 链接到构建卷；`src-tauri/target` 符号链接显示为未跟踪，属于本机环境，不纳入提交。
- Tabhouse 构建命令：在本 worktree 执行 `bash /Volumes/TabhouseBuild/tabhouse-engine/scripts/run-recorded.sh tabhouse-debug-build env -u APPLE_CERTIFICATE -u APPLE_CERTIFICATE_PASSWORD -u APPLE_SIGNING_IDENTITY -u APPLE_ID -u APPLE_PASSWORD -u APPLE_TEAM_ID -u APPLE_API_KEY -u APPLE_API_ISSUER -u APPLE_API_KEY_PATH pnpm tauri build --debug --bundles app --config /Volumes/TabhouseBuild/tabhouse-engine/inputs/tauri-engine230.json`。开发覆盖配置使用独立 Bundle ID `com.tabhouse.engine230` 和名称 `Tabhouse Engine 230`，没有修改产品配置。第一次退出 `1` 的日志为 `logs/20261214-224056-tabhouse-debug-build.XJJL18/`；固定 Rust 后重跑日志为 `logs/20261214-224216-tabhouse-debug-build.cDKPtA/`。后者尚未收取最终结果。
- 本任务环境脚本固定 `RUSTUP_TOOLCHAIN=1.97.1-aarch64-apple-darwin`，未改系统默认 Rust；`CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、dev/test debug 信息关闭、release LTO 关闭、release codegen units 16。这些只服务开发包。Chromium 自带 clang/Rust 将由其固定 DEPS 获取，不以 Tabhouse 的 Rust 版本代替。
- GNU patch 已安装；日志 `logs/20261214-224515-gpatch-install.7qPEkt/` 退出 `0`。工具链实读记录为 `logs/20261214-225035-toolchain-check.jcS8WW/`。没有升级全局 Rust、Xcode 或 pnpm。
- `scripts/prepare-test-data.mjs` 已运行退出 `0`，新测试数据根为 `/Volumes/TabhouseBuild/tabhouse-engine/test-runs/engine230-q6AnYm`。它包含随机端口、仅此安装的 vault key/API token 和禁用自动更新的测试设置；启动时用 `DONUTBROWSER_DATA_ROOT` 指向这里。凭据保留本机私有文件，不输出、不入仓。应用尚未启动，API 认证尚未验证。
- 原 `probe.html` 已原样复制到 `evidence/canvas-input/` 并保存两份 SHA-256。`scripts/canvas-baseline.py` 通过语法检查，准备连接指定新版内核的 loopback CDP，保存 PNG/JSON 并检查噪声关闭的一致性；这是待执行探针，不能作为基线通过证据。后续必须确认临时 Profile 启动参数包含 `--disable-spoofing=canvas`。
- 当前只改本档案；Tabhouse 源码没有改动。原仓库未提交代码保持不动。仍须完成内核补丁移植、实际编译、Tabhouse 启动新内核、代理/CDP/MCP/常规功能、Canvas 基线和项目全量测试；本阶段未完成，也没有运行可重复构建或 bit-for-bit 验证。

### #230 已实际完成的宿主验证（23:07 更新）

- 独立开发包构建退出 `0`，耗时 `759.68 s`，`time -lp` 最大 RSS `3135258624 bytes`；位于本 worktree 的 `src-tauri/target/debug/bundle/macos/Tabhouse Engine 230.app`，实际落盘在构建卷。主程序为 arm64，ad-hoc 签名后的 SHA-256：`df7320bf9fa44be89507a369d5396b2ea3f87f2eceae423ceeb052d4e5cd6a4e`。这只是 Tabhouse 宿主产物，不能当作 Chromium 新内核。
- 首次签名校验退出 `1`（linker-signed 主程序没有 sealed resources），日志 `logs/20261214-225547-tabhouse-signature-before.NfveNj/`。用 `scripts/sign-tabhouse-dev.sh` 依次 ad-hoc 签 sidecar 和 app，复验 `codesign --verify --deep --strict` 退出 `0`：`logs/20261214-225602-tabhouse-local-sign.Y0QsqV/`。这是本地开发运行处理，没有 Developer ID、公证、发布，也没有关闭系统安全机制。
- 已用 `open -n -g --env DONUTBROWSER_DATA_ROOT=<test-root> --env DONUTBROWSER_DATA_DIR=<test-root>/data --env DONUTBROWSER_CACHE_DIR=<test-root>/cache '<本 worktree>/src-tauri/target/debug/bundle/macos/Tabhouse Engine 230.app'` 启动独立实例。`<test-root>` 为前述 `engine230-q6AnYm`。启动请求日志 `logs/20261214-225626-tabhouse-isolated-open.DB6I7N/`。
- `node scripts/check-local-api.mjs <test-root>`（脚本相对构建根）退出 `0`：验证 API token 认证、Profile 列表确实为空、MCP initialize/initialized/tools-list，枚举 135 个工具。日志 `logs/20261214-225656-local-api-smoke.NbV2nF/`，原始响应在 `<test-root>/evidence/`。尚未用这个实例启动任何浏览器 Profile；浏览器级 MCP/CDP 尚未验证。
- `scripts/engine-smoke.py` 已准备并通过语法检查，准备使用该隔离根新建临时 Profile，检查实际版本、Canvas 关闭参数、本地代理入口、DOM/表单/存储/Cookie、MCP 导航/内容与 Canvas 探针，再停止临时 Profile。尚未执行；必须先有真实新内核，并把开发 app 接入该隔离根的 `data/binaries/wayfern/159.0.8154.59/`。

| 实际命令/结果 | 原始日志目录（相对构建根） | 限制 |
| --- | --- | --- |
| `pnpm test` 退出 `1` | `logs/20261214-225626-pnpm-test.YgWZZ1/` | 卡在 `src-tauri/download-xray.test.mjs:80`：断言旧 portable release 的 license 复制命令，但当前 `.github/workflows/release.yml` 仅做 macOS；两文件均与本分支起点一致，本任务未改。没有为通过而删测试或改发布流程 |
| `pnpm test:appimage-metainfo` / `pnpm test:appimage-system-libs` 均退出 `0` | `logs/20261214-225757-test-appimage-metainfo.LfzWZt/` / `logs/20261214-225757-test-appimage-system-libs.1V3LEb/` | 独立补跑，不改变全量失败结论 |
| `pnpm test:rust:unit` 首次退出 `101`：2046 pass / 3 fail / 6 ignored | `logs/20261214-225758-test-rust-unit.NfsSiN/` | 两个 app_dirs 断言受本次 `DONUTBROWSER_DATA_ROOT` 路径命名影响，另一个为 dialer 不可达地址测试；串联的 integration 当时未到达 |
| 隔离 HOME 后 `cargo test --lib` 退出 `101`：2048 pass / 1 fail / 6 ignored | `logs/20261214-230426-cargo-test-lib.ljioBj/` | 保留真实 `.cargo` / `.rustup` 缓存路径，不加载真实应用数据；两个路径测试恢复通过。剩余 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit` 与项目记录的 TUN 环境现象一致；未改现有代理/VPN/TUN，也未跳过该测试 |
| `cargo test --test donut_proxy_integration` 退出 `0`：25 pass | `logs/20261214-230501-cargo-test-donut_proxy_integration.qzttw2/` | 使用隔离 HOME；这是代理自动测试，不替代新内核运行验证 |
| `cargo test --test vpn_integration` 退出 `0`：15 pass | `logs/20261214-230549-cargo-test-vpn_integration.nBnQpQ/` | 不代表真实 VPN/TUN 连接通过；测试环境与输出保留在日志 |
| `pnpm test:donut-sync` 退出 `0`：110 pass | `logs/20261214-225945-test-donut-sync.5pU6dH/` | 本地测试 |
| `pnpm test:sync-e2e` 退出 `0`：15 pass | `logs/20261214-230008-test-sync-e2e.bDvi2W/` | 本地隔离 rclone/sync 测试；未连接真实账号 |

23:07 停点：Chromium GitHub 镜像仍在接收对象，预排队的依赖同步尚未启动；不要重复启动克隆或同步。构建卷已用约 8.1 GiB、剩余约 492 GiB，外接物理卷剩余约 639 GiB。任务仍在 #230，不能报作待验收或让 #231 开工。

### #230 23:13 后续与下载失败诊断

- 主源码镜像克隆检出完成（515298 文件，1900.49 秒、最大 RSS 1872281600 bytes），但运行期间改动 logger 导致外层脚本最终退出 2，原 Git 子进程退出码未捕获，不能记为 0。随后 `git fsck --full` 退出 0、HEAD 与目标 revision 一致、工作树干净，再建立内核分支。证据：`logs/20261214-224002-chromium-clone-mirror.vmnyRS/recovery.txt`、`logs/20261214-231303-chromium-clone-integrity.9EuCCe/`。
- `run-recorded.sh` 已改为完整函数预先解析后执行；`true` 与 `exit 7` 的记录分别为 0、7。不要修改仍在执行的编排脚本。
- 23:14 起执行 `scripts/sync-source.sh`，当前日志 `logs/20261214-231412-gclient-sync.TCYJyq/`。23:28 时仍在两个依赖下载上等待，gclient 已报静默 stall 警告；hooks 尚未执行，不要重复启动同步。
- 用户截图来自本任务隔离开发实例。其日志在 23:01、23:05、23:18 三次记录 `hdiutil: attach failed - 权限被拒绝`；23:18 自动下载达到 3 次上限。下载流程在解压前已经校验 SHA-256；原实现对所有解压错误删除安装包、发送不带原因的事件，前端统一误报损坏。磁盘仲裁日志记录挂载被拒绝，尚不能仅据此确定具体权限来源。
- 当前分支正在修复：保留校验通过的包，缓存再次匹配 SHA-256 时不请求资产数据，解压错误携带原始原因的本地化错误码并停止自动重试；未改生产安装、真实 Profile 或网络配置。11 个语言文件的改动属于本独立分支，与原 main 的未提交翻译改动保持隔离。
- 下载回归测试 `cargo test --lib downloader::tests` 退出 0（27 pass，包括 geoip_downloader 同名筛选），日志 `logs/20261214-232608-download-regression.LUph6L/`。错误翻译和语言键测试退出 0，日志 `logs/20261214-232532-download-ui-tests.pGS1zN/`。这尚不代表更新后的 GUI 应用或 DMG 安装已经验证。
- 为复现挂载错误，单独保存发布者的旧 148 DMG 到 `evidence/download-diagnosis/fingerprint-148.dmg`；这是已发布包的故障诊断，不是另编 148 或改变新内核目标。第一次传输主动停止并保留部分文件，后续通过既有系统代理续传；未改系统代理/VPN/TUN。待完整后与 GitHub 资产 SHA-256 比对，再复用同一文件检查。

### #230 23:40 下载故障修复结果与续接点

- 已确认根因是本任务启动环境：`run-recorded.sh` 将构建 `TMPDIR` 指到 `/Volumes/TabhouseBuild/tabhouse-engine/tmp/`，通过 `open` 启动的测试应用继承该值，解压器又把 DMG 挂载点建在其中。用同一份 DMG、相同 attach 参数，在构建映像内挂载退出 1（权限被拒绝），在 `getconf DARWIN_USER_TEMP_DIR` 返回的系统临时目录挂载退出 0。证据分别为 `logs/20261214-233551-diagnostic-release-dmg-build-tmp.ZQBn5c/`、`logs/20261214-233508-diagnostic-release-dmg-mount.mMFCID/`；没有证据指向用户网络或损坏包。
- 已发布 148 DMG 的 SHA-256 为 `b72f091e2e1a7583eed389c4b8e3534ed355e568af8c8bbf8fc30a25e23ca679`，与 GitHub 资产元数据一致，`hdiutil verify` 退出 0。文件完整保存在 `evidence/download-diagnosis/`，不再需要下载它。首次诊断传输退出 143，续传退出 0；原始日志在 `logs/20261214-232308-download-dmg-diagnosis.sgzCtq/`、`logs/20261214-232645-download-dmg-resume.uJlANZ/`。
- 正确启动入口为 `bash /Volumes/TabhouseBuild/tabhouse-engine/scripts/open-tabhouse-dev.sh`，可经 recorded runner 调用；显式向应用传入系统 `TMPDIR`。应用数据、浏览器二进制和构建缓存仍在外接构建卷。不要继续使用未覆盖 `TMPDIR` 的旧启动命令。不改 Gatekeeper、系统权限、代理、VPN、TUN 或生产应用。
- 本分支代码修复：`src-tauri/src/downloader.rs` 保留校验通过的解压失败包、重新校验后直接复用缓存、返回 `BROWSER_EXTRACTION_FAILED` 及具体原因；`downloaded_browsers_registry.rs` 对该错误停止自动重试并记录真实次数；`src/lib/backend-errors.ts` 与 11 个语言文件同步，删除“损坏且已删除”的误导兜底文案；增加 Rust 与翻译回归测试。补丁快照为 `evidence/download-diagnosis/tabhouse-download-fix.patch`，SHA-256 `cd40a7f1dc4db6166dc55239be81ab29ca7e0a4ad48c4cdf8cb8101c59500907`。
- 原生测试复现错误环境：同一包两次 API 安装失败后仍保留 140187500 字节，SHA-256、mtime 均不变；错误响应包含真实挂载原因，日志确认复用缓存。`scripts/check-download-cache.mjs` 退出 0，日志 `logs/20261214-233651-download-cache-failure-smoke.U60NaE/`，响应另存 `evidence/download-diagnosis/failure-cache-smoke.json`。单独启动、无手动请求干扰时自动流程仅尝试 1 次便停止，检查退出 0，日志 `logs/20261214-233804-download-auto-stop-check.YSMcYg/`。
- 修复环境后，同一个原生测试应用使用保留的缓存完成 148 安装；重复调用两次均返回 HTTP 200、版本 148.0.7778.215，退出 0，日志 `logs/20261214-233858-download-fixed-install-smoke.L7oitz/`。包已安装到隔离根 `data/binaries/wayfern/148.0.7778.215/Chromium.app`；正式 Profile 仍未操作。测试调用与开机自动下载并发期间出现了原有的 already-running/gave-up 日志，最终安装成功；单独的自动重试检查见上一条。这不是 159 目标内核验收，也未启动 148 浏览器。
- 更新后的独立应用构建退出 0，300.09 秒、最大 RSS 3615801344 bytes，日志 `logs/20261214-233021-download-fix-tabhouse-build.URJ9zu/`；本地 ad-hoc 签名验证退出 0，日志 `logs/20261214-233646-download-fix-local-sign.7C0ydu/`。主程序 SHA-256 更新为 `9a735de3ab74eb14e3a69b0ec2cc1cde196d54ad006fb3263925a4d2cc27ad92`。这是包含未提交修复的宿主程序，不是 Chromium 产物。
- `pnpm format`、`pnpm lint` 均退出 0，日志 `logs/20261214-232750-download-fix-format.tzkMEy/`、`logs/20261214-232922-download-fix-lint.SYB9vB/`；`pnpm test` 仍退出 1，原因仍为未改的 Xray portable release 断言，日志 `logs/20261214-233002-download-fix-full-test.2TBLjx/`；隔离 HOME 的 `cargo test --lib` 为 2051 pass / 1 fail / 6 ignored、退出 101，仍只有已记录的 dialer 环境失败，日志 `logs/20261214-233154-download-fix-rust-unit.L0tMau/`。`pnpm e2e:browser` 未运行：本工作树无 `.env`、环境无 `WAYFERN_TEST_TOKEN`、native driver 未安装；上面的原生 API 安装实测不冒充完整原生套件。`git diff --check` 退出 0。
- 23:40 续接：应用 PID 77625，已核实其 `TMPDIR` 为系统临时目录，Profile 仍为空；生产应用 PID 516 保持运行且未改动。Chromium 依赖同步仍在 command session 6434，已推进到 crossbench/devtools 依赖；先 poll 该 session、检查现有日志，不要重复启动。构建卷剩余约 481 GiB，物理外接卷剩余约 629 GiB。尚未跑内核 hooks/GN/Ninja、新内核冒烟、Canvas 或重建一致性；继续 #230，不更新为待验收，不让 #231 开工。已读取 `glint todo help`，阶段未完成故未调用会改变阶段状态的 `todo report`。

### 23:51 终端软件重启续接点（#230 仍进行中）

- 用户准备重启终端软件。现有依赖同步从 23:14 起已运行约 37 分钟，仍在推进；先前给出的剩余 1–3 小时仅为依赖与工具链下载估算，不含编译，不是完成承诺。同步尚无退出码，不能记为成功。
- 已启动独立 tmux 后台接续脚本 `scripts/resume-sync-after-terminal.sh`（路径均相对 `/Volumes/TabhouseBuild/tabhouse-engine`）。专用 socket 为 `tabhouse-engine230`，session 为 `sync`；它等待现有同步完成，如果终端退出导致原流程中断，再对同一 checkout 执行一次恢复，不重复启动并发同步、不删缓存。已验证脚本语法、后台状态为等待、tmux server PID 89721 的 PPID 为 1；实际重启终端尚未验证。
- 检查命令：`tmux -L tabhouse-engine230 list-panes -a -F '#{session_name} #{pane_pid} #{pane_dead} #{pane_dead_status}'`；查看 `evidence/sync-background-status.txt`、`logs/sync-background-console.log` 和最新 `logs/*gclient-*`。`pane_dead=1` 时读取退出码与日志，不把后台会话存在当成仍在下载。已完成依赖可复用；中断中的个别依赖可能重新获取。这套安排针对终端软件重启，重启电脑或拔盘需重新挂载并按记录恢复。
- 本次续接未应用任何内核补丁。已只读扫描上游补丁：series 有效条目为 107 个，加 18 个 fingerprint 补丁合计 125 个，涉及 704 个路径；V8 依赖尚未完整就绪。后续先等同步/hooks、检查新依赖的 AGENTS，再移植、构建、隔离测试。旧记录的 109 个 ungoogled 补丁计数以此解析结果修正。
- 两仓分支、提交和未提交代码保持上一节记录；没有提交、推送、修改生产 Profile 或网络。后台只负责依赖/hooks；#230 仍需真实内核构建和冒烟，#231 不开工、不提前调用会转待验收的 `glint todo report`。

### 2026-12-15 00:45 依赖续接与移植记录（#230 仍进行中）

- 终端重启后原同步仍在执行。23:59:54 原同步 exit 1（`logs/20261214-231412-gclient-sync.TCYJyq/`）：LiteRT 的 Git LFS filter 配置存在，`git-lfs` 可执行文件缺失。已安装 Git LFS 3.8.1，安装 exit 0（`logs/20261215-000219-install-git-lfs.uGwV3Y/`），未运行 `git lfs install`、未改全局过滤器、未跳过 LFS。gclient 保留的 `_bad_scm/src/third_party/litert/srcayy_y0ah` 不删。恢复同步在 `logs/20261214-235958-gclient-sync.L2liS9/`，截至此记录尚无最终退出码，V8 已就绪，DevTools 的 Emscripten 工具包仍下载中。
- 补丁试移植仅写 `porting/159-first-pass/`，没有并发改正在同步的真实源码。107 份 ungoogled + 18 份 fingerprint 输入初次为 111 applied / 12 rejected / 2 deferred-v8（初次运行 exit 1）。补齐依赖后处理 UA、Audio 新构造器、Canvas 新 `shapeText` 和 HDR 路径、V8 上下文变更及 include/flag 冲突。保留 Canvas 倍率/Worker/坐标问题，测试配置必须关闭噪声；没有执行 #231 的完整修复。
- 新增只读旧基底参考 `inputs/ungoogled-chromium-148-reference`，commit `94344c470df2ac723cdf27f2914cb46025d83b20`，用于比对旧补丁，不编译 148。V8 固定 `f2f87d7723b08e31fde6cca9148937ce907309cf`。后续补丁覆盖同名 `.rej` 的问题已按逐补丁日志及原输入核对，旧拒绝文件仅作证据，不能重新盲应用。
- 复合补丁为 `patches/159-first-port/001-ungoogled-fingerprint-port.patch`，SHA-256 `f54e53383dfab3e8d11b31452290f754760481f8a79fc08f3ffd7ac651e2e505`；逐文件输入/输出 hash 在同目录 `manifest.json`，移植说明在 `PORTING.md`。`export-port.py` 实际执行 fuzz 0 干净重放并逐字节比对 704 个目标，exit 0（`logs/20261215-003941-export-ported-patch.SAANhv/`）。这只证明补丁可重放，不代表已编译或二进制可复现。
- tmux 同一 socket 新增 session `build`，执行 `scripts/continue-engine-build.sh`：等待当前同步/hooks，缺少 `deps-revisions.txt` 就停止；否则校验输入 hash、应用补丁、跑 GN 和 `autoninja -C out/TabhouseDev -j 2 chrome`。状态及输出在 `evidence/build-background-status.txt`、`logs/build-background-console.log`。它不自动重试、不签名安装、不启动浏览器或验收。后续手动重建入口 `scripts/build-engine.sh` 保留实际 `args.gn`，不能再次启动并发构建。
- 宿主代码确认仍按 Chromium 大版本调用 Wayfern 专有 API。新增回归先实测失败（exit 101，`logs/20261215-004223-dev-contract-regression-before.QbqVQ0/`），正在加入仅 macOS debug、显式 `TABHOUSE_DEV_ENGINE_VERSION=159.0.8154.59` 的开发协议覆盖，使该版本使用标准 CDP/现有 fallback；其他版本及 release 行为不变。修改在 `src-tauri/src/wayfern_manager.rs`，仅隔离启动脚本传变量。修复后测试、重打包和真实159运行仍待结果，不把旧宿主二进制当作已包含此改动。
- 两仓分支和基底提交沿用前节；原 main 的他人改动未动，没有提交、推送、真实 Profile 或网络配置变更。#230 未完成，不调用转待验收的 `todo report`，#231 不开工。

00:50 补充：开发协议修复后的 `wayfern_manager::tests` 70 passed / exit 0（`logs/20261215-004406-dev-contract-regression-after.DjKYgA/`）；`pnpm format`、`pnpm lint` 均 exit 0（分别 `logs/20261215-004559-dev-contract-format.lgMAPy/`、`logs/20261215-004701-dev-contract-lint.yKiOOH/`）。`pnpm test` 仍在原有 Xray portable release workflow 断言失败，exit 1（`logs/20261215-004732-dev-contract-full-test.8CFCAd/`）；另跑隔离 HOME 的 `cargo test --lib` 为 2052 passed / 1 failed / 6 ignored，exit 101，仍仅文档已有的 dialer 不可达地址/TUN 环境测试失败（`logs/20261215-004745-dev-contract-rust-unit.3obIvK/`）。没有修改失败断言或系统网络。宿主正重打包（tmux `host-build`，`logs/20261215-004950-dev-contract-tabhouse-build.c1JeJ4/`），未把未结束构建当通过。Canvas 冒烟脚本补上 HTTPS、MCP 输入/点击/fallback、前进后退与安全覆盖参数检查，目前仅通过语法检查。上游 `fingerprint_data.h` 的148版本表尚保留，UA/设备一致性留 #231，真实版本验证以产物及 CDP Browser version 为准。

00:58 补充：宿主重建 exit 0（上述 `dev-contract-tabhouse-build` 日志，00:54:19 结束），本地 ad-hoc 签名及严格验证 exit 0（`logs/20261215-005419-dev-contract-local-sign.9Sk69f/`）。新主程序 hash `02ab40b357994521eb41b6e765f1bb1bdf2ba7727978641aef673c772777e559`。先确认隔离实例 Profile 列表为空，再只停止旧测试 PID 77625 并按启动脚本重开；生产 PID 516 未动。新测试实例 PID 61925，鉴权 API/MCP 初始化及135 tools再次 exit 0（`logs/20261215-005721-dev-contract-api-mcp.lLrfOe/`）。这仍是宿主验证，159内核未产出。Chromium LICENSE/AUTHORS 已存 `licenses/`，统一 hash 文件已更新。同步仍在安装 CIPD 包，真实源码未打补丁。

01:02 补充：本轮也补跑了被 `pnpm test` 早停挡住的后续套件：AppImage metainfo 4、system libs 3、donut-sync 110、sync E2E 15 均通过，组合命令 exit 0（`logs/20261215-005744-dev-contract-remaining-tests.ry0ATX/`）；代理集成25、VPN集成15通过，组合命令 exit 0（`logs/20261215-005902-dev-contract-proxy-vpn-tests.qiZ0LK/`）。这些不覆盖 `pnpm test` exit 1 / Rust lib exit 101 的事实，也不代表启用或修改了实际VPN。原生完整浏览器E2E仍缺已有记录的凭据/driver环境，未跑。CIPD缓存仍增长，未启动重复同步。

### #230 2026-12-15 01:28 续接：核查同步假成功

- 恢复同步 `logs/20261214-235958-gclient-sync.L2liS9/` 实际 exit 0，01:14:43 完成、4484.64 秒；hooks `logs/20261215-011443-gclient-hooks.Ug6kEm/` exit 0、01:23:21 完成。但随后 `gclient revinfo -a` exit 1，不能据此认定依赖已完整。
- 核查实际 HEAD 的新脚本 `scripts/audit-dependency-heads.py` 覆盖本轮152个 Git 依赖，首次 exit 1（`logs/20261215-012631-dependency-heads-before.k8cWvb/`），唯一异常是 LiteRT unborn HEAD。其目标提交对象已在本地，空 `git status` 和 `was_synced: true` 都不能证明检出成功。主源码仍未应用补丁，构建编排安全停止 exit 2。
- 完整残留先备份到 `chromium/_bad_scm/litert-before-recovery.r74qIg/src`，未删除旧失败目录。恢复固定提交 `38461529489d6cfb20b152694f05c41d9a566d3e` 首次仍 exit 128：googlesource 镜像的 LFS batch API 返回 HTTP 405，日志 `logs/20261215-012632-litert-checkout-recovery.pUuiGQ/`。
- 仅该依赖仓库设置 `git config --local lfs.url https://github.com/google-ai-edge/LiteRT.git/info/lfs`，使用原项目的 LFS 服务；origin/revision 不变，没有改全局 filter、跳过 smudge 或重复整套同步。正在恢复，日志 `logs/20261215-012709-litert-lfs-upstream-recovery.3D1Im1/`；需等待 checkout、LFS/object fsck 的真实退出码。
- `scripts/record-dependencies.sh` 现在先核查152个真实 HEAD，再原子写入实际 revisions；`sync-source.sh` 调用这一核查；补丁应用脚本也拒绝空 revision 文件和失败审计。外接构建卷可用456 GiB、物理盘605 GiB。#230 继续执行，尚无新版内核产物。

01:34 补充：LiteRT 原上游 LFS 恢复、`git lfs fsck` 和 `git fsck --full` 全部 exit 0，耗时191.21秒；23个大文件约219.6MB，未重新同步其他依赖。`dependency-verification` exit 0（`logs/20261215-013022-dependency-verification.pZTJkG/`），152实际HEAD匹配，241条含CIPD/GCS的revision记录落在 `evidence/deps-revisions.txt`。真实源码应用 exit 0（`logs/20261215-013041-apply-port.NFGShF/`）。首次GN exit 1，仅缺外层 pinned depot_tools 的 hermetic Python 引导文件；执行其自带 `bootstrap_python3` 后 exit 0（`logs/20261215-013123-depot-tools-python-bootstrap.bobhcy/`），Python3.11.8、depot_tools commit不变。GN重跑 exit 0（`logs/20261215-013202-chromium-gn.KX0N3Z/`），37,165 targets、12.57秒、最大RSS约1.62GB。

当前实际编译：`logs/20261215-013229-chromium-build.YdaRY6/`，57,474个初始构建步骤，尚无 `after.txt`。工具链为clang24 `c3223914b50811fb3be915840f06456acb83d096`、Chromium Rust1.101 nightly `41b321963cf979d564d4bb447d9a09347664659f`、GN2616 `4df39f484f1f`、Ninja1.12.1、SDK26.5；args SHA256 `4018a2e84744d9273e8c8b022da73d3d53c550e4fac7554edcc831f7fa79dcb1`。宿主完整当前diff另存 `evidence/tabhouse-current-working-tree.patch`，旧download-only patch只作历史证据。尚未证明SDK完整编译兼容、最低13运行、重建或bit-for-bit一致性。

01:49 补充：本机内存余量多次约53%、swap没有增长，首轮双并发Ninja在7,300余步后主动SIGINT退出，原始exit 2、日志注明 `interrupted by user`，耗时962.98秒、最大单进程RSS约1.36GB；没有编译错误。仅把构建脚本并发改成4，仍限制1个link，GN/source/toolchain不变；等旧进程完全退出后，在同一输出目录续编，未清理任何编译缓存。资源样本与调整原因保存在 `evidence/build-resource-samples.log` 和 `build-concurrency-adjustment.txt`。后续重建默认命令已变为 `autoninja -C out/TabhouseDev -j 4 chrome`。

02:52 编译兼容修复：四并发续编 `logs/20261215-014909-chromium-build.QgGq6c/` 在02:50:19 exit 1，耗时3669.89秒，首个编译错误是旧指纹字体补丁引用已移除的 `kCreateFontByFamily`；不是下载失败。`third_party/blink/renderer/platform/fonts/font_cache.cc` 按159现有枚举改为 `FontFaceCreationType::kFamily`，同步更新移植工作区对应文件，保留其余字体/Canvas逻辑。单对象回归 `autoninja -C out/TabhouseDev -j 4 obj/third_party/blink/renderer/platform/platform/font_cache.o` exit 0（`logs/20261215-025115-font-enum-regression-after.cIXVXh/`）；修改前文件留在 `evidence/build-fixes/font_cache.before-enum.cc`。

当前源码比初始复合补丁多这一项兼容修改，**最终补丁尚待重新导出/干净重放**；不要用旧 `apply-ported-source.py` 覆盖当前源。后续实际重建从构建根运行 `bash scripts/build-engine.sh`，直接保留现有out增量续编；已在原tmux `build` session继续，没有并发第二个build。该轮内存采样50–56%空闲，Blink bindings生成期间swap从约3.6GiB增加至约4.7GiB，记录在资源样本；没有OOM。#230仍未完成。

### #230 2026-12-15 07:51 续编

- 已核验原工作树未变、两仓分支沿用，tmux 旧编译进程已退出；构建卷451 GiB、物理盘600 GiB可用，没有重新同步或清理输出。
- 上轮 `logs/20261215-025202-chromium-build.IMhA8c/` 在03:04:49 exit 1，耗时766.62秒，最大单进程RSS2239561728字节。第二个阻塞是 `element.cc` 旧补丁将159的 `LayoutObject::Style()` 引用返回值当作指针；已按当前头文件约定移除无效的空指针检查和解引用，保留clientrects算法及Canvas逻辑。真实源码与移植working副本同步修改，原文件留在 `evidence/build-fixes/element.before-style-reference.cc`。
- 单对象 `obj/third_party/blink/renderer/core/core_hot/element.o` 回归exit 0，日志 `logs/20261215-075025-element-style-reference-regression.5qkrdj/`；07:51在原tmux session启动四并发完整增量续编。

### #230 2026-12-15 08:00 用户要求暂停、准备移动电脑

- 07:59:40向本任务Ninja发送SIGINT，原始exit 2、日志明确 `interrupted by user`，耗时490.65秒，最大单进程RSS2033254400字节；本轮986/28431步完成，所有历史依赖与out保留，未清缓存。日志 `logs/20261215-075129-chromium-build.qHYpdc/` 的 `after.txt` 已落盘。
- 资源监控进程已停止；专用tmux的build/host-build/sync均退出。通过独立Bundle ID请求测试应用退出并确认PID61925消失；生产Tabhouse未操作。07:52隔离宿主API/MCP复核exit 0：`logs/20261215-075240-resumed-host-api-mcp.NX4eVn/`。
- 外接盘重新连接后，先运行 `hdiutil attach -nobrowse '/Volumes/My PSSD/tabhouse-engine/TabhouseBuild.sparsebundle'`；确认专用tmux没有活动build，再在 `/Volumes/TabhouseBuild/tabhouse-engine` 执行 `bash scripts/build-engine.sh` 增量续编。不重同步、不重置源码、不删除out、不使用旧apply入口；本轮未完成的对象会重编，已完成输出继续复用。
- 后续需要测试宿主时运行 `bash scripts/open-tabhouse-dev.sh`。字体枚举及Style引用适配均在真实源码和scratch working，最终复合补丁仍待导出。#230未完成，#231继续等待，不改为待验收。
- 已执行 `sync`；`hdiutil detach /Volumes/TabhouseBuild` exit 0（disk10 ejected），随后 `diskutil eject /dev/disk8` exit 0。复核挂载表，构建映像及My PSSD均已卸载，可安全拔线。未使用强制卸载、未终止Eagle/CleanMyMac等其他应用；重连后磁盘编号可能变化，不照旧编号操作。

08:33续接：用户要求恢复；既有APFS映像挂载exit 0，核验两仓原分支/提交、两处适配与scratch副本一致、`.ninja_log`存在，未覆盖或重下。原tmux `build` session已启动 `scripts/build-engine.sh` 四并发增量续编。测试宿主仍退出，待需要运行验证时按既有隔离入口启动。

08:39编译适配：恢复轮次 `logs/20261215-083347-chromium-build.2NRCFd/` 在08:35:17 exit 1，耗时89.49秒；旧Canvas导出补丁使用已移除的 `partition_alloc::MaxDirectMapped()`。按159公开头文件改用 `MaxAllocationSize()`，继续保留小于2GiB的分配上限与原噪声算法；真实源码及working副本同步。单对象 `html_canvas_element.o` 回归exit 0，日志 `logs/20261215-083807-canvas-allocation-api-regression.EQDlWk/`；原文件在 `evidence/build-fixes/html_canvas_element.before-allocation-limit.cc`。这是编译接口适配，未开展#231 Canvas语义修复。继续原输出完整构建。

08:58编译适配：`logs/20261215-083918-chromium-build.AtpZEC/` 在08:56:33 exit 1，耗时1034.73秒、完成1269步。`timezone_controller.cc` 新增的 `blink::switches` 与旧指纹补丁的全局 `switches` 同名；将6处 `kFingerprintTimezone` 明确限定为 `::switches`，保留时区行为。真实源码与working同步，备份 `evidence/build-fixes/timezone_controller.before-switch-namespace.cc`。`timezone_controller.o` 单对象回归exit 0：`logs/20261215-085815-timezone-switch-namespace-regression.oYMJgG/`。此前所有增量输出仍保留。

09:29链接适配与卷检查：`logs/20261215-085853-chromium-build.UrkDYN/` 于09:22:50 exit 1，Blink core链接缺少指纹开关和两个UA helper符号。为Blink common/core/modules补充直接ungoogled依赖，两个公开UA helper加 `BLINK_COMMON_EXPORT`，不改算法。三份新BUILD.gn的原件加入pristine/working及targets清单，最终补丁将覆盖707文件；初始704文件补丁仍为历史记录。

首次链接回归 `logs/20261215-092545-blink-component-link-regression.47lYg5/` GN通过，但Ninja在读once_cell源文件时遇到APFS error 999、exit 1；系统日志对应一次disk11读错误，保存在 `evidence/build-volume-read-error-20261215.log`，不能归为编译错误。源文件Git blob一致、100次stat及链接dry-run全部exit 0：`logs/20261215-092706-source-stat-check.vwq3SP/`。随后对构建卷和物理外接卷分别只读verifyVolume，均报告OK、exit 0：`logs/20261215-092759-build-volume-verification.cW0Gxe/`、`logs/20261215-092834-backing-volume-verification.yqO0du/`。未执行修复、重格式化或清理；读错误原因未确定，继续监测并重试链接回归。

10:27链接回归通过：`logs/20261215-092907-blink-component-link-regression-retry.S9Twft/` 于10:26:47 exit 0，4546步完成，`libblink_common.dylib`、`libblink_core.dylib`、`libblink_modules.dylib` 均成功链接。相关头文件变更触发的增量重编已完成；继续同一out的完整chrome目标。该次无Ninja读错误；尚无完整Chromium.app运行验收。

### 路线建立时的记录

- 2026-12-14：早期 22 条工作项曾合并为 6 条问题任务；其备份保留在 `~/.glint/backups/tabhouse-map-replan-20261214/`。这两种划法都不再作为开发路线。
- 2026-12-14：按用户对终端上下文与 workflow 的要求，保留 #230、#231、#235 的编号，重排为同一功能下三个顺序阶段；#232 内容并入 #231，#233/#234 内容并入 #235。合并前文件已另行备份，移出的规划没有标为完成或放弃。
- 本轮只修改地图、待办规划和本档案；未创建开发分支/工作区、下载编译、运行浏览器测试、迁移真实配置或发布。

续接：读 `AGENTS.md` 和本档案，用 `glint map --project Tabhouse` 看到顺序，再读用户已安排阶段的待办与前置交接包。首次开工入口为 #230。


## #235 阶段3 可安装、可升级、可回滚测试候选（2026-12-21）

### 交付范围与候选

- 同一 #231 源码与产物，不重选内核、不新建工作区。测试渠道候选 `artifacts/engine-159-stage235-r1/`（1009 文件、5 符号链接、`952M`），manifest SHA256 `43b30690f02dc1c35c71c4ef19bd89848f243a09a84da1dd1f9ce148afcf125e`，Ed25519 签名前缀 `b9a6da31729986a7`；公钥固定在 `src-tauri/engine-release.pub`，私钥 `keys/engine-test-signing.key`（0600、仓库外）。ad-hoc 签名，未公证、未发布，未宣称上线。
- 安装/升级/回滚实现 `src-tauri/src/engine_lifecycle.rs`：验签清单→逐文件/符号链接哈希与顶层未登记文件→嵌套 `codesign`→宿主架构/OS/App/sidecar 兼容→磁盘余量→锁→staging→原子 rename；失败清理 staging 并保留可用版本；同版本重装幂等。取消/中断在复制前后均返回 `ENGINE_INSTALL_CANCELLED`。
- 合成 Profile：`backup_profile`（停用检查、整目录 tar、可选 Argon2id+AES-256-GCM 加密、每份随机 salt、文件哈希与脱敏 seed 摘要）、`restore_profile_backup`（校验后暂存、原目录另存 `pre-restore`）、`migrate_profile_to_copy`（新 UUID/新目录，保留 seed/配置/浏览器数据，写入根与 `profile/` 两处 `engine-binding.json`）、`check_profile_launch`/`check_profile_launch_for_version` 阻止旧内核打开绑定到新版本或更新格式的唯一目录。
- Tauri 入口已注册 11 个命令；`settings-dialog.tsx` 高级页新增受管内核区（清单/验签状态/启用/回滚/选择候选目录预检安装），`profile-info-dialog.tsx` 数据页新增内核绑定/备份/恢复/迁移副本。11 个 locale 同步；`test_no_unused_tauri_commands` 通过。

### 验证与原始退出码

| 验证 | 结果 | 证据 |
| --- | --- | --- |
| `cargo +1.97.1 test --lib engine_lifecycle` | exit 0，10 passed | 本档案记录 |
| `cargo +1.97.1 test --test engine_lifecycle_candidate`（含 `TABHOUSE_STAGE235_CANDIDATE` 真候选） | exit 0，5 passed；真实候选 1009 文件/5 链接、主程序 SHA256 一致、codesign ok、notarized=false | 同左 |
| 隔离宿主构建 `pnpm tauri build --debug --bundles app` | exit 0，`logs/20261221-190039-tabhouse-stage235-host-build.caeghV` | 新宿主 19:05 签名通过 |
| 宿主 API/MCP `check-local-api.mjs` | exit 0，135 工具，0 Profile | `scripts/check-local-api.mjs` |
| 宿主 `engine-smoke.py` | exit 0；Canvas 95.15625、差异 0、pixelHash `c20daad8`、`--disable-spoofing=canvas`、SOCKS5/MCP/CDP/HTTPS/清理通过 | `test-runs/engine230-q6AnYm/evidence/engine-smoke-20261221-190837/` |
| `engine231-noise-runner.py` | 首轮 exit 0 但有 1 项 perfRead 0.76 vs 0.71 ms（seedr3，门槛 5%）；复跑 exit 0、failures 空 | `evidence/engine231-noise-20261221-192232` / `-192321` |
| `engine231-runtime-audit.py --label stage235` | exit 0，三模式 failures 空 | `evidence/engine231-runtime-stage235-20261221-192354/` |
| `engine231-identity-audit.py` | exit 0，failures 空；新 Profile seed 独立、跨重启稳定、canvasNoise=false | `evidence/engine231-identity-20261221-192505/` |
| `scripts/stage235-boundaries.py` | exit 0，failures 空；WebRTC 策略开关存在、无本地候选泄漏；localStorage/sessionStorage/IndexedDB/Cache/Service Worker 通过；死代理创建 Profile 被 `PROXY_NOT_WORKING` 拒绝；同 Profile 二次启动接管原进程且原 PID 存活；导入合成副本获得新 ID | `evidence/stage235-boundaries-20261221-191755/` |
| `pnpm test` | exit 1（既有 Xray portable license 断言，位置 `src-tauri/download-xray.test.mjs:80`） | `logs/20261221-192546-stage235-pnpm-test.9ah8w4` |
| 隔离 HOME `cargo +1.97.1 test --lib` | exit 101：2061 passed / 2 failed（dialer 不可达地址、proxy_rotation 受环境 `HTTP_PROXY=127.0.0.1:7897` 影响）/ 6 ignored；去掉代理环境后 `proxy_rotation` 单测通过 | `logs/20261221-192706-stage235-cargo-test-lib.PwwfFu` |
| `pnpm lint:js`、`cargo fmt --check`、`cargo clippy --lib --tests -D warnings` | 全部 exit 0 | 本档案记录 |

### 已知限制与未做

- 未干净重建、未 bit-for-bit、未实测 macOS 13（只核对 `minos 13.0` 声明）、未 Developer ID 签名/公证、未发布。`spctl` 对 ad-hoc 构建拒绝，`require_notarized=false` 仅用于测试渠道。
- 未跑 Turnstile 与 CreepJS/Pixelscan/BrowserScan 等检测站；需要授权测试出口。生产 `canvasNoise` 保持关闭，真实 Profile/seed/网络/代理未改，未迁移真实账号。
- 网络边界仅验证启动策略开关、WebRTC 无候选与死代理拒绝；真实断网/重连/旁路/双栈出口和 DNS 泄漏需授权测试出口。存储边界用合成数据覆盖主要站点存储、锁、克隆导入导出与崩溃恢复的单元级路径；完整原生浏览器 E2E 缺环境/凭据未跑。
- `proxy_rotation` 单测受当前 shell `HTTP_PROXY` 影响，属于环境现象，未改现有代理配置。

### 维护说明

- 安全版本检查：每版发布前用签名 manifest 固定 `chromium_revision`、`v8_revision`、`patch_sha256`、`toolchain_sha256`、`licenses`；升级 Chromium 前先查上游安全公告与 fingerprint-chromium 兼容表，再在同一分支移植并重跑 `stage231` 与 `stage235` 套件。
- 每版回归：`cargo test --lib engine_lifecycle`、`cargo test --test engine_lifecycle_candidate`（带候选路径）、宿主 `check-local-api` + `engine-smoke`、`engine231-noise/runtime/identity`、`stage235-boundaries`，最后跑项目全量并保留原始退出码。
- 证书/补丁债务/成本巡检：每季度检查测试签名密钥轮换与备份、Developer ID/公证到期、补丁文件数（当前 705）与上游漂移、构建卷剩余空间（本次 439 GiB）和 component 构建产物体积。
- 脱敏诊断：只导出 `engine_inventory_status`（版本、验签状态、事件）、`host_facts`、manifest 哈希与 seed 摘要；不输出 seed 原值、Cookie、账号、代理凭据或私钥。

## #335 指纹检测基准（2026-12-21）

### 目标与固定条件

- 目标：在同一台机器、同一候选内核、同一合成配置下，用专门检测指纹浏览器“干不干净”、内部一致性、自动化/篡改迹象的网站和开源项目对比 Tabhouse 自维护内核与真实 Chrome，找出仍会露馅的属性。
- 工作树 `/Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine`，分支 `feat/macos-engine-maintenance`，未提交；构建根 `/Volumes/TabhouseBuild/tabhouse-engine`；测试根 `test-runs/engine230-q6AnYm`；宿主 `target/tabhouse/debug/bundle/macos/Tabhouse Engine 230.app`；候选 `artifacts/engine-159-stage235-r1`。
- 候选主程序 SHA256 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`；`engine-manifest.json` SHA256 `43b30690f02dc1c35c71c4ef19bd89848f243a09a84da1dd1f9ce148afcf125e`；manifest 记录 `159.0.8154.59`、`chromium_revision feb46ee808abee961e9321277b70b55697d3f8ad`、`v8_revision f2f87d7723b08e31fde6cca9148937ce907309cf`、705 个补丁文件。
- 真实 Chrome `/Applications/Google Chrome.app`，版本 `159.0.8154.110`。机器 Apple M5、macOS `26.5.2`、10 核、locale `zh_CN`、时区 `Asia/Taipei`。
- 未使用真实 Profile、真实 seed、Cookie、账号、代理或生产 `canvasNoise`；未使用正式出口、检测站账号，未发布。生产 `canvasNoise` 保持关闭。

### 本地可复跑基准

- 脚本与夹具：`/Volumes/TabhouseBuild/tabhouse-engine/tests/fp-benchmark/runner.py`；夹具包含 `creepjs`、`sannysoft`、`detect-headless`、`fingerprint.min.js`、`botd.esm.js`、`cross-thread.html`、`libraries.html`。脚本把夹具复制到每次运行的 `evidence/<label>/fixtures/`，把每个用例的结果写入 `evidence/<label>/<case>/result.json`，总表写入 `summary.json`；浏览器 Profile 在 `evidence/<label>/profiles/`，不会触碰宿主真实 Profile。
- 复跑命令：
  ```bash
  cd /Volumes/TabhouseBuild/tabhouse-engine
  python3 tests/fp-benchmark/runner.py --label fp335-$(date +%Y%m%d-%H%M%S)
  ```
- 5 个对照用例：`cand`（候选，`--fingerprint=230335 --fingerprint-platform=macos --fingerprint-brand=Chrome --fingerprint-hardware-concurrency=10 --disable-spoofing=canvas`）、`cand-cr`（追加 `clientrects`）、`cand-crfg`（追加 `clientrects,font,gpu`）、`chrome`（真实 Chrome，无额外开关）、`chrome-noauto`（真实 Chrome + `--disable-blink-features=AutomationControlled`）。所有用例都带 `--remote-debugging-port=0` 等统一测试开关，通过本地 CDP 读取结果。
- 最近完整运行：`evidence/fp335-run3`，`summary.json` 的 `exit_code = 0`，5 个用例 `errors` 均为空。早期 `evidence/fp335-run1`、`evidence/fp335-run2` 是 `detect-headless` 的 alert/CDP 处理迭代，退出码 2，属于测试脚本问题，不是候选内核失败；原始目录保留。

### 检测站与本地项目清单

| 站点/项目 | 地址 | 测什么 | 判读口径 | 误报/注意 | 授权出口 | 本轮状态 |
| --- | --- | --- | --- | --- | --- | --- |
| CreepJS | `https://abrahamjuliot.github.io/creepjs/` | Lies、Headless/Stealth、Worker/iframe、Canvas/WebGL/Audio/Fonts、clientRects、DOM 属性 | Lies 越少越好；Headless/Stealth 百分比接近 0；跨线程值一致 | CDP 自动化会让真实 Chrome 的 `navigator.webdriver` 为 true，需用 `chrome-noauto` 作基线；`likeHeadless` 的 25 不代表失败 | 本地副本不需要；上游站点访问需要授权出口 | 已用本地副本跑完 |
| bot.sannysoft | `https://bot.sannysoft.com` | `navigator.webdriver`、headless、Chrome 对象、plugins、permissions | 全部绿色；`webdriver` 不应 present | 测试通过 CDP 启动 Chrome 时 `webdriver` 可能为 present，属于测试环境假阳性 | 本地副本不需要；上游站点访问需要授权出口 | 已用本地副本跑完 |
| infosimples/detect-headless | `https://github.com/infosimples/detect-headless` | 传统 headless 检测、webdriver、时间差等 | 无 headless 项 | CDP 自动关闭 alert 会让 `time-elapse` 在所有用例误报；`image`、`mouse-move` 在无真实鼠标事件时为 undefined | 本地运行不需要 | 已本地运行 |
| FingerprintJS | `https://github.com/fingerprintjs/fingerprintjs` | `visitorId` 与组件哈希 | 同环境应稳定；与真实 Chrome 比对差异 | 不同浏览器版本/字体/GPU 会自然产生不同 visitorId，不能单独当作失败 | 本地运行不需要 | 已本地运行 |
| BotD | `https://github.com/fingerprintjs/BotD` | 自动化/headless 检测、各检测器结果 | `bot:false` | 真实 Chrome 在 CDP 下会 `bot:true`（`detectWebDriver`），需用 `chrome-noauto` 作基线 | 本地运行不需要 | 已本地运行 |
| Pixelscan | `https://pixelscan.net` | IP、时区、语言、硬件、Canvas/WebGL、自动化一致性、代理检测 | 关注一致性/不协调项；总分只作参考 | 时区/IP 判断对测试出口敏感，必须用授权住宅代理复测 | 需要授权测试出口 | 未在浏览器中测试；仅 HTTP 探测返回 200 |
| Iphey | `https://iphey.com` | MX Score、Browser/Location/IP/Hardware/Software 分类 | 分类结果一致；不只看总分 | 依赖出口 IP 与地理位置，直连结果参考价值有限 | 需要授权测试出口 | 未测；HTTP 200 |
| BrowserScan | `https://browserscan.net` | Authenticity 分数、Bot 信号、IP/WebRTC/DNS、时区 | 关注扣分项与 IP/WebRTC/DNS 一致性 | 需要授权出口，部分检测需页面交互/账号 | 需要授权测试出口 | 未测；HTTP 301 |
| BrowserLeaks | `https://browserleaks.com` | WebRTC、Canvas、WebGL、Fonts、TLS/JA3、Client Hints 原始数据 | 分项排查泄漏与不一致，无总分 | WebRTC 真实本地 IP、DNS 泄漏需结合出口判断 | 外部 IP/TLS/DNS 检测需要授权出口 | 未测；HTTP 200 |
| Whoer | `https://whoer.net` | 匿名度、IP/DNS/WebRTC/时区 | 匿名度与泄漏项 | 直连探测返回 403/Cloudflare，需真实浏览器与授权出口 | 需要授权出口和浏览器 | 未测；HTTP 403 |
| AmIUnique | `https://amiunique.org` | 指纹唯一性/数据库统计 | 作为独特性参考，不追求完全相同 | 数据库统计受样本和出口影响，不能替代内部一致性检查 | 需要授权测试出口 | 未测；HTTP 200 |
| Cover Your Tracks | `https://coveryourtracks.eff.org` | 追踪保护/指纹唯一性 | 隐私与追踪评估参考 | 不直接检测自动化，需与 CreepJS/BrowserLeaks 交叉 | 需要授权测试出口 | 未测；HTTP 200 |
| headless-cat-n-mouse | `https://github.com/paulirish/headless-cat-n-mouse` | headless 与 evasion 对照 | 对照实验参考 | 已克隆未运行，需单独适配 | 本地运行不需要 | 未运行 |

### 与真实 Chrome 的差异表（`evidence/fp335-run3`）

| 检测项 | Tabhouse `cand` | Tabhouse `cand-cr` | Tabhouse `cand-crfg` | 真实 Chrome `chrome` | 真实 Chrome `chrome-noauto` | 结论 |
| --- | --- | --- | --- | --- | --- | --- |
| 浏览器版本 | `Chrome/159.0.8154.59` | 同左 | 同左 | `Chrome/159.0.8154.110` | 同左 | 候选与系统 Chrome 小版本不同，属于版本差；UA-CH `uaFullVersion` 同步为 `.59` / `.110` |
| CreepJS Lies | `1`（`Element.getClientRects: ["unknown ghost dimensions"]`） | `0` | `0` | `0` | `0` | 候选默认 clientRects 噪声造成 1 个 Lie；关闭 clientrects 后归零 |
| CreepJS Headless | `0` | `0` | `0` | `33` | `0` | Chrome 默认因 CDP/`navigator.webdriver=true` 被误判；`chrome-noauto` 与候选一致 |
| CreepJS Stealth | `0` | `0` | `0` | `0` | `0` | 无差异 |
| `fakeShadowRoot` | `true` | `true` | `true` | `false` | `false` | 候选多出的 DOM 属性，最明确的暴露点 |
| WebGL renderer | `Apple M2` | `Apple M2` | `Apple M5` | `Apple M5` | `Apple M5` | 候选默认伪装为 M2，与真实 M5 不一致；`--disable-spoofing=gpu` 可恢复 |
| WebGL `MAX_SAMPLES` | `4` | `4` | `8` | `8` | `8` | 与 renderer 同步变化，默认参数与真实机器不符 |
| 字体列表 | `17`，缺 `MuktaMahee Regular` | `17` | `18` | `18` | `18` | 字体伪装在同平台下隐藏系统字体；`--disable-spoofing=font` 可恢复 |
| `clientRects.lied` | `true` | `false` | `false` | `false` | `false` | 与 CreepJS Lie 同一根因 |
| FingerprintJS `visitorId` | `bda9f89a1d166b02a4adc1bc7f58fdd4` | 同左 | `ed9f3104555859960673643b41711009` | `ed9f3104555859960673643b41711009` | 同左 | GPU/font 伪装会改变 visitorId；关闭后可复现真实 Chrome |
| bot.sannysoft | 全部 passed；`webdriver missing` | 同左 | 同左 | `webdriver present (failed)` | 全部 passed | Chrome 默认失败是 CDP 自动化痕迹，不是候选问题 |
| detect-headless | 仅 `time-elapse` 被标 headless；`image`、`mouse-move` 为 undefined | 同左 | 同左 | `webdriver` + `time-elapse`；`image`、`mouse-move` 为 undefined | 仅 `time-elapse`；`image`、`mouse-move` 为 undefined | `time-elapse` 是所有用例的误报（CDP 自动关闭 alert）；`image`/`mouse-move` 是缺少真实输入事件 |
| BotD | `{bot:false}` | `{bot:false}` | `{bot:false}` | `{bot:true, botKind:"headless_chrome"}` | `{bot:false}` | Chrome 默认被 `detectWebDriver` 判为自动化；候选正常 |
| 跨线程一致性 | UA/platform/cores/language/UA-CH/canvasPixel 全部 `true` | 同左 | 同左 | 同左 | 同左 | 未发现主线程、Worker、iframe 的跨线程不一致 |
| Worker 指纹哈希 | `b8ad37...` | 同左 | `f33066...` | `8b11a6...` | 同左 | 与 GPU/font 伪装相关；`cand-crfg` 仍因客户端补丁与 Chrome 不同 |

### 下一轮修复优先级

1. **P0：移除或门控 `fakeShadowRoot`。** 该属性由 `third_party/blink/renderer/core/dom/element.idl` / `element.cc` 的 ungoogled 补丁注入，真实 Chrome 不存在；它直接出现在 CreepJS 的 `htmlElementVersion.keys` 和 features 列表，是最明确的暴露点。需要决定是否对所有模式禁用，或仅在明确指纹伪装场景下启用。
2. **P0：处理 clientRects 噪声导致的 CreepJS Lie。** 当前合成配置只传 `--disable-spoofing=canvas` 时，clientRects 仍被扰动，CreepJS 报 `Element.getClientRects: ["unknown ghost dimensions"]`；`cand-cr` 关闭 clientrects 后 Lies 为 0。需要决定生产 Profile 启动开关是否加入 `clientrects`，或在噪声关闭时不再注入 clientRects 噪声。不要直接改真实 Profile 或生产 `canvasNoise`。
3. **P1：GPU 伪装与真实机器不一致。** 候选报告 `Apple M2` 且 `MAX_SAMPLES=4`，真实机器是 `Apple M5` / `8`；`--disable-spoofing=gpu` 后恢复一致。需要评估同平台 Profile 是否默认关闭 GPU 伪装，或将 WebGL renderer/参数表改为与当前机器匹配。
4. **P1：字体伪装导致缺失系统字体。** 同平台下字体补丁按 hash 隐藏约 2% 字体，导致缺少 `"MuktaMahee Regular"`（17 vs 18）；`--disable-spoofing=font` 可恢复。建议同平台 Profile 默认不启用字体伪装，跨平台时才使用替代字体逻辑。
5. **P2：补测候选不加 `--fingerprint` 时的 `navigator.webdriver`。** 当前候选用例带指纹开关且未走 CDP 自动化开关；需要确认 `webdriver` 行为是内核补丁还是测试启动参数造成，避免把测试假阳性当成产品差异。
6. **P2：补齐 CreepJS 独立测试页与外部站点。** 尚未运行 CreepJS 的独立 `tests/workers.html`、`iframes.html`、`fonts.html`、`domrect.html`、`timezone.html`、`window.html`、`prototype.html`、`emojis.html`、`machine.html`、`math.html`、`screen.html`、`extensions.html`、`proxy.html`；尚未用授权测试出口访问 Pixelscan、Iphey、BrowserScan、BrowserLeaks、Whoer、AmIUnique、Cover Your Tracks；尚未通过 Tabhouse 宿主 API 启动合成 Profile，当前是直接启动候选二进制、使用同一合成 seed/开关。`detect-headless` 的 `time-elapse`、`image`/`mouse-move` 误报需要在判读口径中保留。

### 验证与原始退出码

| 验证 | 结果 | 证据 |
| --- | --- | --- |
| `python3 tests/fp-benchmark/runner.py --label fp335-run3` | exit 0，5 个用例 errors 为空 | `evidence/fp335-run3/summary.json` |
| 候选主程序/manifest 哈希核对 | `02ca601d...` / `43b30690...` 与 #235 一致 | 本轮 `shasum -a 256` 输出 |
| 早期脚本迭代 `fp335-run1`、`fp335-run2` | exit 2；错误为 `detect_headless` 的 alert/CDP 处理问题 | `evidence/fp335-run1/summary.json`、`evidence/fp335-run2/summary.json` |
| 宿主 API 状态 | 本轮未启动，`host_before`/`host_after` 均为 `not_running` | `evidence/fp335-run3/summary.json` |

### 未跑项与授权边界

- 外部站点 Pixelscan、Iphey、BrowserScan、BrowserLeaks、Whoer、AmIUnique、Cover Your Tracks 未在浏览器中跑；Whoer 直连返回 403，其余仅 HTTP 探测。它们依赖授权测试出口、可能的检测站账号和页面交互，按用户要求单独取得授权。
- CreepJS 上游站点、bot.sannysoft 上游站点未直接访问；本轮使用本地夹具副本，避免未授权出口并保证同一份检测代码。
- 未使用正式出口、真实账号、真实 Profile、真实 seed、Cookie、代理或生产 `canvasNoise`；未发布。
- 未修改 #235 宿主代码、候选包或生产开关；#335 的产物是基准脚本、夹具、证据和本档案记录。

### 下一阶段提示词建议

继续在 `/Volumes/TabhouseBuild/tabhouse-engine/tests/fp-benchmark/` 扩展基准：先补 CreepJS 独立测试页和候选无 `--fingerprint` 对照，再修复 P0 `fakeShadowRoot` 与 clientRects 噪声；随后在获得授权测试出口后，用同一合成 Profile 跑 Pixelscan、Iphey、BrowserScan、BrowserLeaks、Whoer、AmIUnique、Cover Your Tracks，并把原始结果追加到 `evidence/fp335-run3` 之外的新运行目录。修复后重跑 `runner.py` 与 #231/#235 回归，确认生产 `canvasNoise` 仍关闭、真实 Profile/seed/网络未改。

### 外部检测站实测（2026-12-21 22:55）

- 测试出口：本机 `http://127.0.0.1:7897`（mihomo），候选与 Chrome 使用同一出口；IP 质量按用户指示暂不展开，仅记录与浏览器指纹相关的站点判读。
- 运行器：`/Volumes/TabhouseBuild/tabhouse-engine/tests/fp-benchmark/external_runner.py`；复跑命令：
  ```bash
  cd /Volumes/TabhouseBuild/tabhouse-engine
  python3 tests/fp-benchmark/external_runner.py --label fp335-external-$(date +%Y%m%d-%H%M%S) --case cand,chrome
  ```
- 运行结果：`evidence/fp335-external-run3` 退出码 0，Chrome 9 个站点全部采集完成，候选 8 个站点成功、Iphey 超时；候选 Iphey 与 Cover Your Tracks 在 `evidence/fp335-external-run4` 补跑，退出码 0；Chrome Iphey 在 `evidence/fp335-external-run5` 补跑，退出码 0；Chrome Cover Your Tracks 在 `evidence/fp335-external-run6` 补跑，退出码 0。所有运行均使用独立合成 Profile，不触碰真实 Profile/seed/Cookie。
- 站点结果与差异：
  | 站点 | 候选结果 | 真实 Chrome 结果 | 结论 |
  | --- | --- | --- | --- |
  | CreepJS 上游 | FP ID `0e79e35f...`；Headless `0%`、Stealth `0%`、like headless `25%`；WebGL Apple M2；字体 `17/51` | FP ID 与候选不同；WebGL Apple M5；字体 `18/51` | 与本地夹具一致；M2/M5 与字体差异成立 |
  | bot.sannysoft 上游 | WebDriver missing/passed、WebDriver Advanced passed、Chrome present、Plugins 5、Languages `zh-CN,zh` | 与候选一致 | 未发现额外自动化暴露 |
  | Pixelscan | `Your Browser Fingerprint is inconsistent`；`Timezone spoofed`、`Proxy detected`、**`Masking detected`**、`No automated behavior detected`；Font hash `d4c310...` | `inconsistent`；`Timezone spoofed`、`Proxy detected`、`No automated behavior detected`；**无 `Masking detected`**；Font hash `24d9fa...` | 时区/代理是出口与 locale 现象；`Masking detected` 是候选额外暴露，需继续核对是否为 GPU/font 伪装导致 |
  | Iphey | MX Score `90`，`Unreliable`；Browser `Chrome`、HARDWARE/SOFTWARE `Everything is fine`；IP `35.73.76.216` | MX Score `90`，`Unreliable`；其余一致 | 分数与 `Unreliable` 主要来自出口/locale 匹配，候选与 Chrome 无差异 |
  | BrowserScan | Authenticity `90%`，`Different time zones -10%`，Bot Detection `No`；Unmasked Renderer `Apple M2`；Fonts `334`；Fonts hash `5035B4F3`；Client Rects `132953E6`；Canvas `40621E9F`；WebGL Report `17B3215F` | Authenticity `90%`，`Different time zones -10%`，Bot Detection `No`；Unmasked Renderer `Apple M5`；Fonts `342`；Fonts hash `A6BE88C9`；Client Rects `1F4B140E`；Canvas `40621E9F`；WebGL Report `6CB17264` | GPU/字体/ClientRects 差异在第三方站点复现；Canvas 相同 |
  | BrowserLeaks | IP 页 `Local IP Address n/a`、`Public IP Address n/a`；WebRTC 子页本地/公网均为 `-`；WebGL Unmasked Renderer `Apple M2`；WebGL Image Hash `52497E...`；JA4 与 Chrome 一致；JA3 不同 | WebRTC 本地/公网为空；WebGL `Apple M5`；WebGL Image Hash 同候选；JA4 同候选；JA3 不同 | 未发现 WebRTC 泄漏；GPU 差异成立；JA3 受出口/TLS 影响，不能单独归因内核 |
  | Whoer | 伪装 `73%`；`浏览器自动化: 无`；`WebRTC: 已隐藏`；WebGL `Apple M2`；Canvas `12d8ab92`；CPU 10 / RAM 16；IP 质量 `90%` | 伪装 `73%`；`浏览器自动化: 无`；`WebRTC: 已隐藏`；WebGL `Apple M5`；Canvas `12d8ab92`；CPU 10 / RAM 16；IP 质量 `90%` | 仅 GPU 差异；未发现自动化或 WebRTC 暴露 |
  | AmIUnique | User-Agent Chrome 159；Platform `MacIntel`；Timezone `UTC+08:00`；Hardware concurrency 10；Device memory 16；WebGL Renderer `Apple M2`；字体列表存在 | 同 UA/平台/时区/核心/内存；WebGL Renderer `Apple M5` | 仅 GPU/字体差异；未发现自动化特征 |
  | Cover Your Tracks | 已点击 `TEST YOUR BROWSER` 并跳转 `firstpartysimulator.org/kcarter`；页面只返回 `TESTING YOUR BROWSER`，未出现最终追踪结果 | 同左 | 未取得最终结果，属于未完成项；需更长时间或站点行为复核，不据此判断候选失败 |

- 外部站点暴露优先级更新：
  1. **P0：Pixelscan `Masking detected` 是候选独有项。** 真实 Chrome 在同一出口没有该项；候选出现该项，结合 BrowserScan/Whoer/CreepJS 的 `Apple M2` 与字体差异，应优先关闭同平台 GPU/font 伪装并复测。
  2. **P0：`fakeShadowRoot` 与 clientRects 噪声仍是本地 CreepJS 的明确暴露点。** 外部站点未直接展示 `fakeShadowRoot`，但本地 CreepJS 已给出 `true` 和 Lies=1，修复后需重跑外部站点确认无回归。
  3. **P1：GPU 与字体伪装已由 BrowserScan、Whoer、CreepJS、AmIUnique 四方复现。** 候选 Apple M2、MAX_SAMPLES=4、字体 17/334 与 Chrome Apple M5、8、18/342 不一致。
  4. **P1：Pixelscan 的 `Timezone spoofed`、BrowserScan 的 `Different time zones -10%` 在候选与 Chrome 同时出现。** 这是出口 Asia/Tokyo 与系统 Asia/Taipei、locale zh-CN 不匹配造成的环境差异，不归因内核；若后续用匹配地区的授权出口复测，应单独对比。
  5. **P2：Whoer/AmIUnique/Cover Your Tracks 未发现候选独有自动化特征。** Whoer 的 `浏览器自动化: 无`、WebRTC 隐藏，BrowserLeaks WebRTC 无本地/公网 IP；Cover Your Tracks 未出最终结果，保留未完成。
- 外部运行退出码记录：
  - `evidence/fp335-external-run1`：exit 2（候选 Iphey 超时，其余站点已采集）。
  - `evidence/fp335-external-run2`：exit 0，但 Chrome 用例因 Profile 目录重名未实际启动，不作为对照依据。
  - `evidence/fp335-external-run3`：exit 0（候选 + Chrome 全量，正式对照）。
  - `evidence/fp335-external-run4`：exit 0（候选 Iphey + Cover Your Tracks 补跑）。
  - `evidence/fp335-external-run5`：exit 0（Chrome Iphey 补跑）。
  - `evidence/fp335-external-run6`：exit 0（Chrome Cover Your Tracks 补跑）。


## #343 修复 #335 指纹暴露项并复测（2026-12-22）

### 目标与固定条件

- 目标：按 #335 优先级修掉候选独有的 P0/P1 暴露，并用同一套本地/外部基准复测对齐真实 Chrome；P2 补测 `navigator.webdriver` 归因。
- 固定边界沿用 #335：工作树 `/Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine`（分支 `feat/macos-engine-maintenance`，未提交）、构建根 `/Volumes/TabhouseBuild/tabhouse-engine`、测试根 `test-runs/engine230-q6AnYm`、宿主 `target/tabhouse/debug/bundle/macos/Tabhouse Engine 230.app`；未改真实 Profile/seed/Cookie/网络/代理/生产 `canvasNoise`，未新建工作区、未重选内核、未用正式出口或检测站账号。
- 新候选 `artifacts/engine-159-stage343-r1`：主程序 SHA256 `02ca601d6772db548f18bff62da6795a9b455e4a27253dc63b35f7e1d8295885`（组件构建，入口二进制未变），`engine-manifest.json` SHA256 `7cf0b7a5a5f1ed3c8fa62053e838909fe3a916842b4b85c5b0170d1f921f99b2`，版本 `159.0.8154.59`，manifest 1009 files / 5 symlinks；`libblink_core.dylib` SHA256 `db177da5f386f71f91d2c261d82550710cd0f00649cd9ac309ffb84102693a81`。
- 补丁 `patches/159-stage343-fp-fix-r1/`：704 个改动文件，patch SHA256 `793ab66226358b8074f657862d55e982363001086da12144e85d45f287a89434`，fuzz-0 replay exit 0、`all_target_bytes_equal=true`（`logs/20261222-011738-engine343-export-port.aJfvyf`）；`inputs/manifest.json` 的 `ported_patch` 已指向该补丁，`compilation_verified=true`、`compilation_log=logs/20261222-011017-chromium-build.fikZYS`（exit 0）。`evidence/applied-port.json` 由 `apply-ported-source.py` 重写为 704 files。
- 真实 Chrome `/Applications/Google Chrome.app` `159.0.8154.110`，机器 Apple M5 / macOS 26.5.2 / 10 核 / locale zh_CN / Asia/Taipei。

### 根因与代码修改

1. **P0 `fakeShadowRoot`**：ungoogled DOM 补丁在 `element.idl` 暴露了 `fakeShadowRoot` 属性（`Element::FakeShadowRoot()`）。已在 `element.idl`、`element.h`、`element.cc` 移除该属性和实现，所有模式不再出现。
2. **P0 clientRects 噪声**：`Document` 构造时按 `--fingerprint` 无条件生成 rect 噪声，`element.cc`/`range.cc` 的 offset/scale 直接叠加，CreepJS 判定 ghost dimensions（Lies=1）。新增 `Document::ShouldApplyClientRectsNoise()`：要求 `--fingerprint` 且 `!switches::IsFingerprintSamePlatform()` 且未被 `--disable-spoofing=clientrects` 禁用；`element.cc`/`range.cc` 的 rect offset/scale 与 `GetClientRectsNoAdjustment` 的 Scale 全部改用该判断。
3. **P1 GPU 伪装**：`webgl_fingerprint.cc` 的 `GetActiveWebGLConfig()` 对同平台返回 `nullptr`，WebGL 直接上报真实 GPU（Apple M5、`MAX_SAMPLES=8`）；跨平台仍走原配置表，`--disable-spoofing=gpu` 优先。
4. **P1 字体伪装**：`font_cache.cc` 的 2% 随机隐藏分支加 `!switches::IsFingerprintSamePlatform()`，同平台返回全部本机字体（18 个，含 `MuktaMahee Regular`）；跨平台替代字体逻辑保留。
5. **同平台判定**：`components/ungoogled/ungoogled_switches.h` 新增 `inline bool IsFingerprintSamePlatform()`，`--fingerprint` 存在且 `--fingerprint-platform` 等于当前 OS（缺省也视为同平台）时为真；为后续跨平台门控提供统一入口。
6. **P0 Pixelscan `Masking detected`**：A/B 证据（`evidence/fp343-pixelscan-ab1`～`ab5`、`fp343-pixelscan-clean`）显示：字体伪装（font hash `d4c31074`）与 canvas noise（font hash `24d9fa4d`，即便 font/gpu 关闭）各自都会触发 `Masking detected`；canvas 与 font 都关、或无 `--fingerprint` 时为 `No masking detected`；GPU 单独关不消除。基准合成配置已带 `--disable-spoofing=canvas`，修复后同平台 font/gpu/clientrects 自动关闭，外部实测已无该项。
7. **P2 `navigator.webdriver`**：探针 `evidence/fp343-webdriver-probe` 与 `fp343-webdriver-probe-stage343`：候选有无 `--fingerprint` 均 `false`，Chrome 默认 `true`、加 `--disable-blink-features=AutomationControlled` 后 `false`。差异来自内核补丁 `009-webdriver.patch`（`third_party/blink/renderer/core/frame/navigator.cc` 删除了 `AutomationControlledEnabled()` 检查），不是指纹开关；`--remote-debugging-port=0` 是让 Chrome 置位 `AutomationControlled` 的测试条件。
8. **版本差**：候选 `159.0.8154.59` 与 Chrome `159.0.8154.110` 的补丁版本差保留说明，不当作指纹缺陷；候选 `uaFullVersion` 如实为 `.59`。

### 本地基准（同一套 runner.py，exit 0）

- 命令：`python3 tests/fp-benchmark/runner.py --label fp335-fix-$(date +%Y%m%d-%H%M%S)`；证据 `evidence/fp335-fix-20261222-020103/`，`exit_code=0`。
- 首次运行 `evidence/fp335-fix-20261222-015505` 因新候选首次冷启动（外接盘页缓存未热）超过 runner 的 90 秒 `DevToolsActivePort` 等待，`cand`/`cand-cr` 误报 `No DevToolsActivePort`（exit 2）；进程随后都正常启动，缓存热后按原命令重跑 exit 0，作为正式结果。
- `cand` / `cand-cr` / `cand-crfg` 三种候选模式结果一致：CreepJS `totalLies=0`、`lies={}`、`fakeShadowRoot=false`、`clientRects.lied=false`、`headlessRating=0`、`stealthRating=0`、`likeHeadlessRating=25`；WebGL renderer `ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)`、`MAX_SAMPLES=8`；字体 `18` 且包含 `MuktaMahee Regular`；FingerprintJS `visitorId=47720e0d76d24230ed5e2223a9f29290` 与 `chrome`/`chrome-noauto` 完全一致；BotD `bot=false`；跨线程一致性 `ua/platform/hardwareConcurrency/language/uaFullVersion/canvasPixel` 全部 `true`；sannysoft `failed` 为空；detect-headless 仅 `time-elapse`（与 Chrome 相同）。
- 对照 `chrome`：`headlessRating=33`、sannysoft `webdriver-result failed`（因未加 `AutomationControlled` 且 CDP 开启）；`chrome-noauto`：`headlessRating=0`、sannysoft 无 failed，与候选对齐；其余字段一致。`chrome` 的 BotD `bot=true` 来自其自动化标志，`chrome-noauto` 为 `false`。

### 外部基准（同一测试出口 `http://127.0.0.1:7897`，exit 0）

- 命令：`python3 tests/fp-benchmark/external_runner.py --label fp335-ext-fix-$(date +%Y%m%d-%H%M%S) --case cand,chrome`；证据 `evidence/fp335-ext-fix-20261222-020202/`，`exit_code=0`（Iphey 候选超时单列，见下）。
- **Pixelscan**：候选与 Chrome 均为 `No masking detected`，候选独有 `Masking detected` 已消失；Font hash 两者同为 `24d9fa4d7560080fd70da371973bafeb`（152+ 字体）；`Timezone spoofed`、`Your Browser Fingerprint is inconsistent` 两者都有，属出口/ locale 现象。
- **BrowserScan**：候选与 Chrome 均为 `Unmasked Renderer = ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)`、`Fonts = 342`、`Fonts hash A6BE88C9`、`Client Rects 1F4B140E`、`Canvas 40621E9F`、`WebGL Report 6CB17264`、`WebGL 2D037D8F`、`Audio 114F3E9E`、`visitor ID BB274A4D`、`Bot Detection No`；候选 `WebGPU Report 659455C1` 与 Chrome `0C954923` 仍不同（新发现，列为后续待办）；`Different time zones -10%` 两者都有。
- **CreepJS 上游**：候选与 Chrome `FP ID` 同为 `4ff97189...`，WebGL 均 `Apple M5`，字体均 `18/51` 含 `MuktaMahee Regular`，Canvas `54110d3a`、WebGL 参数 `e5546a85` 一致；候选 WebRTC host connection `blocked`（Chrome 有 mDNS candidate），属出口/策略差异；候选 worker hash `f33066b2` vs Chrome `8b11a671` 属版本差。
- **Whoer**：候选与 Chrome 均 `WebGL = ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)`、`Canvas 12d8ab92`、`浏览器自动化: 无`、`CPU 10 / RAM 16`；候选 `WebRTC: 已隐藏`、Chrome `N/A`，属策略/出口差异；伪装分候选 `63%`、Chrome `63%`。
- **AmIUnique**：候选与 Chrome 均 `WebGL Renderer = ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)`、UA/Platform/Timezone/cores/memory 一致，字体列表均为 213+（同 UA）；无候选独有项。
- **BrowserLeaks**：WebGL 子页文本候选与 Chrome 完全一致（`Unmasked Renderer Apple M5`、`WebGL Report Hash 9822CC32BDCFB429B14747FABB2F1DCA`、`WebGL Image Hash 52497E308A4259F66BF07A8977E40D65`）；Canvas、Fonts 子页文本一致；WebRTC 候选 `No Leak`/`-`、Chrome 为空；TLS 页 JA4 一致，JA3/JA4_o 与 GREASE 因出口/TLS 栈不同（候选 JA3 `9cd42a54...`、Chrome `4ab3c558...`），不归因内核。
- **sannysoft 上游**：候选与 Chrome 均 `WebDriver missing (passed)`、`WebDriver Advanced passed`、`Chrome present (passed)`、`WebGL Apple M5`。
- **Iphey**：候选两次 `Connection timed out`（`evidence/fp335-ext-fix-20261222-020202` 与补跑 `fp335-ext-fix-iphey-20261222-022117`），Chrome 正常 `MX Score 90 / Unreliable`；#335 补跑 `fp335-external-run4` 候选曾正常出结果，故属站点/出口波动，本次记为未完成。
- **Cover Your Tracks**：候选已进入结果页（`Here are your Cover Your Tracks results...`，三个指标字段文本为空），Chrome 停在 `TESTING YOUR BROWSER`；未取得最终结果，如实记为未完成。
- 时区/代理差异：BrowserScan 出口 IP 时区 `America/Los_Angeles`、本机 `Asia/Taipei`、locale `zh-CN`，候选与 Chrome 同时出现 `Different time zones -10%` / `Timezone spoofed`，属出口与 locale 现象，不归因内核。

### 回归验证（原始退出码）

| 检查 | 结果 | 日志/证据 |
| --- | --- | --- |
| `engine231-noise-runner.py` 首轮 | exit 2，1 项 `performance.perfUrl` 波动（seed 17.43 vs native 16.57 ms，超 5% 门槛） | `logs/20261222-021328-engine343-noise.WOq9GI` / `evidence/engine231-noise-20261222-021329` |
| `engine231-noise-runner.py` 复跑 | exit 0，failures 空 | `logs/20261222-021410-engine343-noise-rerun.tfZ84Q` / `evidence/engine231-noise-20261222-021410` |
| `engine231-runtime-audit.py --label stage343` | exit 0，三模式 failures 空 | `logs/20261222-021434-engine343-runtime.f4yraE` / `evidence/engine231-runtime-stage343-20261222-021435` |
| `engine231-identity-audit.py` | exit 0，failures 空 | `logs/20261222-021536-engine343-identity.QOJ9iI` / `evidence/engine231-identity-20261222-021536` |
| `stage235-boundaries.py` | exit 0，failures 空 | `logs/20261222-021605-engine343-boundaries.g2m7j2` / `evidence/stage235-boundaries-20261222-021605` |
| 宿主 `engine-smoke.py` | exit 0 | `logs/20261222-021719-engine343-host-smoke.Br7BBp` / `test-runs/engine230-q6AnYm/evidence/engine-smoke-20261222-021720` |
| `cargo +1.97.1 test --lib engine_lifecycle` | exit 0，10 passed | `logs/20261222-021752-engine343-cargo-lib.OoAJVh` |
| `TABHOUSE_STAGE235_CANDIDATE=artifacts/engine-159-stage343-r1 cargo +1.97.1 test --test engine_lifecycle_candidate` | exit 0，5 passed | `logs/20261222-021810-engine343-cargo-candidate.iDqlp8` |

- 配套改动：`scripts/engine231-baseline.py` 的源码完整性断言改为读取 `inputs/manifest.json` 的 `ported_patch`（原硬编码 r2 manifest 已与当前源码不符），主程序哈希断言仍为 `02ca601d...`；`scripts/stage235-candidate.py` 改读 `evidence/engine343-final-artifact.json`、输出到 `artifacts/engine-159-stage343-r1`；`scripts/stage235-boundaries.py`、`tests/fp-benchmark/runner.py`、`tests/fp-benchmark/external_runner.py` 的候选路径改到 stage343；`src-tauri/tests/engine_lifecycle_candidate.rs` 的 manifest SHA256 改为 `7cf0b7a5...`（主程序哈希未变）。
- 构建日志：`logs/20261222-011017-chromium-build.fikZYS`（autoninja `-j 4 chrome`，exit 0）；签名 `logs/20261222-015052-engine-sign-and-preflight.duGmmP`（exit 0）；产物记录 `logs/20261222-015309-engine343-final-artifact.zzwnXp`（exit 0）；候选打包 `logs/20261222-015242-engine343-candidate.VvvFto`（exit 0）。

### 未完成与后续待办

- 本轮解决的是 #335 已发现的已知差异，不代表永久无事：候选 `159.0.8154.59` 与真实 Chrome `159.0.8154.110` 的版本对齐、Cover Your Tracks 最终结果、CreepJS 独立测试页、BrowserScan 新发现的 `WebGPU Report` 差异（候选 `659455C1` vs Chrome `0C954923`）、Iphey 候选超时、后续 Chromium 版本漂移与补丁重移植，仍作为后续待办。
- 跨平台（如 Windows 伪装）场景的同平台判定与字体/GPU 替代逻辑只保留门控路径，本轮未做跨平台实测。
- `element.cc`、`range.cc` 保留未使用的 `base/command_line.h`、`components/ungoogled/ungoogled_switches.h` include，不影响编译，留待下次导出时清理。

## #344 对齐候选与 Chrome 剩余差异并处理版本漂移（2026-12-22）

### 固定边界与现状

- 沿用 #343 候选 `artifacts/engine-159-stage343-r1`（Chromium `159.0.8154.59`，`engine-manifest.json` SHA256 `7cf0b7a5a5f1ed3c8fa62053e838909fe3a916842b4b85c5b0170d1f921f99b2`）与基线补丁 `patches/159-stage343-fp-fix-r1`（704 文件，SHA256 `793ab66226358b8074f657862d55e982363001086da12144e85d45f287a89434`，`evidence/applied-port.json` 校验通过）。
- 本机参照 Chrome `/Applications/Google Chrome.app` 已自动漂移到 `159.0.8154.113`（#343 时为 `.110`）。
- 本轮无内核源码改动，未修改候选产物与补丁；仅用合成 Profile，未改真实 Profile/seed/Cookie/网络/代理/生产 `canvasNoise`，未发布、未推上游。

### 实测结论与证据（1–5 项）

1. **版本对齐评估（不做本轮升级，显式标注版本差）**
   - 已 fetch `refs/tags/159.0.8154.113`（远端可用到 `.115`）。`159.0.8154.59..113` 共 1383 个文件变更，V8 子模块由 `f2f87d7` 升至 `ac27cdef9`，与现有 704 个补丁路径存在 **38 个重叠冲突**（含 WebGL、DOM、Canvas2D、`runtime_enabled_features.json5`）。
   - 结论：本轮不做 Chromium 小版本升级，避免高冲突重移植；改为在 `tests/fp-benchmark/runner.py` 与 `tests/fp-benchmark/external_runner.py` 的 `summary.json` 中显式记录 `candidate_version`（`Chrome/159.0.8154.59`）、`browser_reference_version`（`Chrome/159.0.8154.113`）与 `version_note`，明确 `.59` vs `.113` 补丁版本差不属于指纹缺陷。

2. **BrowserScan `WebGPU Report` 差异（归因站点非确定性，不改内核）**
   - 证据：`evidence/fp344-webgpu-*`、`evidence/fp344-bs-webgpu-*`（含 `fp344-bs-webgpu-repeat-104047-8d5ddb/results.json`、`fp344-webgpu-site-logic-105014-ee74c2`）及抓站脚本 `tmp/fp344/bs/BfxglQ1l.js`。
   - 实测候选与 Chrome 的 WebGPU adapter 信息、25 项 features、36 项 limits、13 项 `wgslLanguageFeatures` 集合内容完全一致，`/webgpu` 详情页 498 行仅 hash 一行不同。
   - 根因：站点 `BfxglQ1l.js` 计算 `webGPUHash` 时对 `Array.from(navigator.gpu.wgslLanguageFeatures)` 未排序，而 `Set` 迭代顺序跨进程变化；同一浏览器（Chrome 或候选）重复三次均得到不同 hash（如候选 `F28B6B24` / `0C954923` / `E959C9F9`，Chrome `4CC9DE23` / `0C954923` / ...），且两者均出现过 `0C954923`。不对内核 WebGPU 做修改或门控。

3. **Cover Your Tracks 完整结果与 `external_runner.py` 修复**
   - 前期排查证据：`evidence/fp344-cyt-105243-3c6f96`、`fp344-cyt-net-105712-5ccee7`、`fp344-cyt-repeat-105934-9f5aa7`（两边网络请求均为 150、0 失败；确认旧 `wait_text` 含 `'tracking'` 且结果表单元格异步填充，易在未渲染完时抓空）。
   - 修复 `tests/fp-benchmark/external_runner.py`：点击 `#kcarterlink` 前等待选择器就绪（`wait_selector`），点击后改用 `wait_js` 等待 `Blocking tracking ads?`、`Blocking invisible trackers?`、`Protecting you from fingerprinting?` 三项指标均出现非空结果（超时 90s），并补充版本参照字段及失败退出码检查。
   - 复跑 `evidence/fp344-ext-20261222-202034`（exit 0，双端 `wait_js_matched=true`）：
     - 候选与 Chrome 的 `fpi_whorls` 指纹参数完全一致：`hardware_concurrency=10`、`audio=124.0434748024636`、`canvas_hash_v2=27a08312f1d31b143698441b995b436e`、`webgl_hash_v2=8f4eb9f6e865a93a6310d42ee59762c5`；
     - 均判定 `Your browser has a nearly-unique fingerprint`（候选 15.67 bits / 1 in 52186.5，Chrome 15.45 bits / 1 in 44732.0；此前单测均为 `unique fingerprint` / 18.28 bits）；
     - 唯一差异在追踪拦截项（候选 `Partial protection` vs Chrome `No`），非指纹一致性问题。

4. **CreepJS 独立测试页与 `runner.py` 修复重跑**
   - 新增 `tests/fp-benchmark/creepjs-independent.html` 并接入 `tests/fp-benchmark/runner.py`。首轮 `evidence/fp344-local-20261222-110331`（exit 0）暴露两处测试页脚本 bug：以 `!Number.isInteger` 判 `clientRectsConsistent` 误伤正常小数文本布局；从 WebGL1 读取 `MAX_SAMPLES` 返回 `null` 误报 lie。
   - 修复：改为校验连续两次读取完全一致、宽高为正且匹配固定 CSS 布局（`#probe-box` 346×146、`#probe-inline` 90×24）、range rect 落在元素内；`MAX_SAMPLES` 仅在 `webgl2` 读取与校验（`4/8/16`），`runner.py` 优先取 `webgl2` 汇总并加入版本参照字段。
   - 复跑命令：`cd /Volumes/TabhouseBuild/tabhouse-engine && python3 tests/fp-benchmark/runner.py --label fp344-local-fix`，证据 `evidence/fp344-local-fix/summary.json`，原始退出码 **0**。5 个用例（`cand`、`cand-cr`、`cand-crfg`、`chrome`、`chrome-noauto`）全部 `errors=[]`，独立页均达到：`completed=true`、`liesCount=0`、`fakeShadowRoot=false`、`clientRectsConsistent=true`、`crossThreadConsistent=true`、`maxSamples=8`、`renderer=ANGLE (Apple, ANGLE Metal Renderer: Apple M5, Unspecified Version)`。

5. **Iphey 候选超时根因定位（开发态 `DCHECK` 崩溃，非代理/指纹问题）**
   - `evidence/fp344-ext-20261222-202034`（exit 0）：候选 `iphey` 因旧 `wait_text=['MX SCORE']` 提前命中页面骨架，抓到 `Temporary value / 0 MX SCORE`，`profiles/cand-iphey/browser.log` 显示渲染进程已崩溃；Chrome 正常 `MX SCORE 90 / Unreliable`。
   - 修正 `external_runner.py` 将 `iphey` 改为 `wait_js` 等待 `Temporary value` 消失并出现最终判定（超时 75s）后补跑 `evidence/fp344-ext-iphey-20261222-202328`（原始退出码 **2**）：
     - Chrome（20:25:21，15.08s）：`ok=true`、`wait_js_matched=true`、`MX SCORE 90 / Unreliable`、`BROWSER: Chrome`、`HARDWARE/SOFTWARE: Everything is fine`；
     - 候选（20:23:32，60.85s）：`ok=false`、`error=Connection timed out`，页面实际崩溃提示“喔唷，崩溃啦！错误代码：6”。
   - 核对 `fp344-ext-iphey-20261222-202328`、`fp344-ext-20261222-202034` 及 `#343` 的 `fp335-ext-fix-20261222-020202`、`fp335-ext-fix-iphey-20261222-022117` 四份 `profiles/cand-iphey/browser.log`，**全部命中同一处上游 Blink `DCHECK` 崩溃**：
     `FATAL:third_party/blink/renderer/core/css/resolver/style_resolver.cc:2206` `DCHECK failed: g_null_atom == ComputeBaseComputedStyleDiff(animation_base_computed_style, *style_snapshot)`（`Field diff: width_(was "Length(Fixed, 768)", should be "Length(Fixed, 703.816)")`）→ `Received signal 6`（`SIGABRT`）。
   - 确认 `style_resolver.cc` 不在 `patches/159-stage343-fp-fix-r1/` 补丁中；根因是当前开发态候选 `TabhouseDev/args.gn` 为 `is_official_build = false`、`is_component_build = true`（启用 `DCHECK`），而正式 Chrome 编译期关闭 `DCHECK`。本轮不改内核、不编造通过，留待正式/关闭 `DCHECK` 的构建复测 Iphey。

### 原始退出码台账（#344）

| 验证命令 / 运行 | 原始退出码 | 证据路径与说明 |
| --- | --- | --- |
| `python3 tests/fp-benchmark/runner.py --label fp344-local-20261222-110331` | 0 | `evidence/fp344-local-20261222-110331/summary.json`（独立页初版，暴露 2 个脚本 bug） |
| `python3 tests/fp-benchmark/runner.py --label fp344-local-fix` | 0 | `evidence/fp344-local-fix/summary.json`（修完 2 个 bug + 版本参照字段，5 用例全绿） |
| `python3 tests/fp-benchmark/external_runner.py --label fp344-ext-20261222-202034 --only iphey,coveryourtracks --case cand,chrome` | 0 | `evidence/fp344-ext-20261222-202034/summary.json`（Cover Your Tracks 双端完整；Iphey 候选提前命中骨架且后台崩溃） |
| `python3 tests/fp-benchmark/external_runner.py --label fp344-ext-iphey-20261222-202328 --only iphey --case cand,chrome` | 2 | `evidence/fp344-ext-iphey-20261222-202328/summary.json`（Chrome 通过；候选因 `style_resolver.cc:2206` DCHECK 触发 `SIGABRT` 崩溃超时） |

### 第 6 项：下次 Chromium 版本升级移植检查清单

1. **锁定基线**：以 `patches/159-stage343-fp-fix-r1/`（704 文件，SHA256 `793ab662...`）和 `evidence/applied-port.json` 为唯一起点，不回退旧补丁。
2. **重点复核上游冲突文件**：逐项人工核对与上游变更重叠的 **38 个冲突文件**（重点关注 WebGL、DOM、Canvas2D、`runtime_enabled_features.json5`），以及 V8 子模块升级（如 `f2f87d7` → `ac27cdef9`）对 `src/inspector/v8-runtime-agent-impl.cc`（`addBindings`、`messageAdded`）与 `gni/v8.gni` 的影响。
3. **核对指纹门控不回退**：
   - `components/ungoogled/ungoogled_switches.h` 的 `IsFingerprintSamePlatform()`；
   - `element.idl` / `element.h` / `element.cc` 不再暴露 `fakeShadowRoot`；
   - `Document::ShouldApplyClientRectsNoise()` 在同平台下关闭 clientRects 噪声；
   - `webgl_fingerprint.cc` 在同平台下返回真实 GPU/参数，`font_cache.cc` 在同平台下不随机隐藏本机字体；
   - `009-webdriver.patch` 行为一致；顺带清理 `element.cc`/`range.cc` 中历史遗留未用 include。
4. **构建开关与 `DCHECK` 验证**：正式/准发布构建需启用 `is_official_build = true` 或显式设置 `dcheck_always_on = false`，并在该产物上复测 Iphey 以确认无 `style_resolver.cc:2206` 渲染崩溃。
5. **升级前必跑全套回归（保留原始退出码）**：
   - 补丁导出 fuzz-0 干净重放 + `apply-ported-source.py` 校验 + 签名与 version 预检；
   - `scripts/engine231-noise-runner.py`、`scripts/engine231-runtime-audit.py`、`scripts/engine231-identity-audit.py`；
   - `scripts/stage235-boundaries.py` 与隔离宿主 `engine-smoke.py`；
   - 两套 Cargo 测试：`cargo +1.97.1 test --lib engine_lifecycle` 与 `TABHOUSE_STAGE235_CANDIDATE=<新候选> cargo +1.97.1 test --test engine_lifecycle_candidate`；
   - 本地指纹基准 `tests/fp-benchmark/runner.py`（含 `creepjs-independent.html`）与外部检测站基准 `tests/fp-benchmark/external_runner.py`（核对 `candidate_version` / `browser_reference_version` / `version_note`，覆盖 Pixelscan、BrowserScan、Iphey、Cover Your Tracks、CreepJS）。

## #363 正式发布态内核构建、签名公证与宿主合入（2026-12-23）

### 独立 Release 构建、签名与 Apple 公证

- 新增独立发布态 GN 配置 `inputs/release.gn` 与脚本 `scripts/build-engine-release.sh`（沿用同一 `chromium/src` 与 `patches/159-stage343-fp-fix-r1` 704 文件补丁，保留 `out/TabhouseDev` 不动）：`is_debug = false`、`is_component_build = false`、`dcheck_always_on = false`、`is_official_build = false`、`symbol_level = 0`、`use_thin_lto = false`、`concurrent_links = 1`、`mac_deployment_target = "13.0"`、`proprietary_codecs = true`。
- 构建日志：`logs/20261222-203219-chromium-release-gn.RIAbOq`（`gn gen out/TabhouseRelease --fail-on-unused-args`，exit 0）与 `logs/20261222-203253-chromium-release-build.TZauqr`（`autoninja -C out/TabhouseRelease -j 4 chrome`，exit 0，4h28m32s）。产出 576 MB 独立单包 `out/TabhouseRelease/Chromium.app`，`otool -L` 仅依赖包内 `Chromium Framework.framework` 与系统库，零外部 component dylib。
- 新增签名与公证脚本 `scripts/sign-engine-release.py`（复用 `inputs/ungoogled-chromium-macos/entitlements/` 的 Hardened Runtime entitlements，对 16 个 Mach-O 与 10 个 Bundle ID 逐一签名并校验）：
  - 使用本地 Developer ID Application 证书签名并经本机 `notarytool` keychain profile 提交 Apple 公证，结果 `Accepted`（Submission ID `d5b6b919-e206-4663-9245-584454d7689a`，日志 `evidence/notary-log-d5b6b919-e206-4663-9245-584454d7689a.json`）；
  - `xcrun stapler staple` / `validate` 通过，`spctl --assess --type execute --verbose=2` 返回 `accepted / source=Notarized Developer ID`；
  - 首轮脚本在最后一行 `--version` 预检触发 Python `dict(**os.environ, TMPDIR=...)` 重复键 bug（日志 `logs/20261223-010225-engine363-release-sign-notarize.wD0ns9`，exit 1，公证与 `spctl` 已先完成）；修复该行后单独运行 `--version` 预检输出 `Chromium 159.0.8154.59`（exit 0）。
- 产物记录与签名打包：`scripts/record-release-artifact.py`（`logs/20261223-010800-engine363-release-artifact.tYodd3`，exit 0）生成 `evidence/engine363-release-artifact.json`；`scripts/package-release-candidate.py`（`logs/20261223-010803-engine363-release-package.46uAuX`，exit 0）生成独立单包候选 `artifacts/engine-159-release-r1`：
  - `files = 489`、`symlinks = 5`、`bytes = 600320582`（572 MiB，较开发态 1009 文件大幅精简）；
  - `executable_sha256` = `9ec42a34f0926daf0eacc0f4f95e04bd43f5873b9cb6f6a6b309aaba1358ef0b`；
  - `engine-manifest.json` SHA256 = `96c516e5b36bff6b270f0d03d33ac5cd38bf1961f7f32d7b3f2622749cacce65`（Ed25519 签名通过 `src-tauri/engine-release.pub` 校验，`codesign=ok`、`spctl_ok=True`）。

### Tabhouse Release 宿主集成改动

- `src-tauri/src/engine_lifecycle.rs`：新增 `is_managed_engine_version`、`active_managed_engine_version`、`protected_managed_versions`；`engine_install` / `engine_activate` / `engine_rollback` 完成后自动同步 `DownloadedBrowsersRegistry`；`engine_install` 的 `require_notarized` 默认值改为 `!cfg!(debug_assertions)`（Release 构建默认强制校验 Apple 公证，Debug 允许测 ad-hoc 包）。
- `src-tauri/src/wayfern_manager.rs`：`supports_wayfern_contract` 在 macOS（Debug 与 Release 均生效）下识别受 `engine-manifest.json` 管理的自维护内核，走标准 Chromium + fingerprint-chromium 协议，避免 Release 宿主误走上游 Wayfern >=151/152/155 私有协议。
- `src-tauri/src/browser_version_manager.rs`：`get_browser_release_types("wayfern")` 在 macOS 下优先返回已激活的自维护内核版本，使新建配置默认选中 `159.0.8154.59` 而非回退拉取 GitHub 的 148。
- `src-tauri/src/downloaded_browsers_registry.rs`：`cleanup_unused_binaries_internal` 保护当前激活与回滚目标版本的自维护内核不被后台清理误删。
- `src/components/settings-dialog.tsx`：移除硬编码 `requireNotarized: false`，由后端按 Debug/Release 默认策略决定；`src-tauri/tests/engine_lifecycle_candidate.rs` 更新为指向 `artifacts/engine-159-release-r1` 并启用 `require_notarized = true` 严格校验。

### 全套回归与原始退出码（#363）

| 验证项 | 原始退出码 | 证据 / 说明 |
| --- | --- | --- |
| 外部基准 `external_runner.py --only iphey,coveryourtracks,pixelscan,browserscan --case cand,chrome` | 0 | `evidence/fp363-release-ext-20261223-010825/summary.json`：**Iphey 候选 15.03s 正常完成**（`90 MX SCORE`、`BROWSER: Chrome`、`HARDWARE/SOFTWARE: Everything is fine`，`style_resolver.cc:2206` DCHECK 崩溃与 `ANGLESwapCGLLayer` 重复类警告全部消失）；Pixelscan `No masking detected`、BrowserScan `Fonts(342)`/Apple M5、Cover Your Tracks `fpi_whorls` 全对齐 Chrome（`.59` vs `.113`） |
| 本地基准 `runner.py --label fp363-release-local` | 0 | `evidence/fp363-release-local/summary.json`（33s，5 用例 `errors=[]`，独立 CreepJS 页全 `liesCount=0` / `fakeShadowRoot=false` / `clientRectsConsistent=true` / `crossThreadConsistent=true` / `maxSamples=8` / Apple M5） |
| `engine231-noise-runner.py`（首轮 / 复跑1 / 复跑2） | 2 / 2 / 0 | 首轮 4 项 `perfRead` 0.08ms 波动、复跑1 仅 1 项 `perfUrl` 波动（零语义失败）；复跑2 `logs/20261223-011924-engine363-release-noise-rerun2.QaiQpG` / `evidence/engine231-noise-20261223-011924` exit 0、`failures=[]` |
| `engine231-runtime-audit.py --label release363` | 0 | `logs/20261223-011411-engine363-release-runtime.rVW83l` / `evidence/engine231-runtime-release363-20261223-011412`（三模式 `failures=[]`，90 帧渲染 median 16.7ms） |
| `engine231-identity-audit.py`（有窗口 / `--headless`） | 2 / 0 | 夜间后台启动（`open -n -g`）窗口被 macOS 遮挡进入 `visibilityState=hidden` 暂停 `requestAnimationFrame` 触发 15s CDP 超时；非遮挡 `--headless` 复跑 `logs/20261223-012644-engine363-release-identity-headless.ZDIzdv` / `evidence/engine231-identity-20261223-012645` exit 0（2 Profile × 2 重启 `failures=[]`） |
| `stage235-boundaries.py` | 0 | `logs/20261223-011531-engine363-release-boundaries.BP6nke`（隔离宿主链接到 `artifacts/engine-159-release-r1/Chromium.app`） |
| `engine-smoke.py --test-root test-runs/engine230-q6AnYm` | 0 | `logs/20261223-011812-engine363-release-smoke.Sqsh6u`（测试后隔离宿主 0 Profile） |
| `cargo +1.97.1 test --lib`（全量，去代理环境） | 101 | 2063 passed / 1 failed（既有 mihomo TUN 环境下 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`）/ 6 ignored；受改模块 `engine_lifecycle` 11、`wayfern_manager`、`browser_version_manager` 4、`downloaded_browsers_registry` 14、`test_no_unused_tauri_commands` 全通过 |
| `TABHOUSE_STAGE235_CANDIDATE=.../artifacts/engine-159-release-r1 cargo +1.97.1 test --test engine_lifecycle_candidate` | 0 | 5 passed（严格 `require_notarized = true`，`notarized=true`） |
| `typos`、`biome check`、`cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings -D clippy::all`、`pnpm lint`、`git diff --check` | 0 | `logs/20261223-012644-engine363-pnpm-lint.U4vRkN`（exit 0） |
| `pnpm test` | 1 | `logs/20261223-012722-engine363-pnpm-test.zfLNDL`（唯一失败仍为既有 `src-tauri/download-xray.test.mjs:80` portable license 断言；`backend-errors.test.mjs` 等其余套件全过） |

### 合并与交接边界

- 已在工作树 `/Users/longshun/Desktop/Program/00_use/tabhouse-macos-engine` 的 `feat/macos-engine-maintenance` 分支完成本地提交；未推送、未打 `v*` 标签、未改动生产真实 Profile/seed/Cookie/网络。
- 主目录 `/Users/longshun/Desktop/Program/00_use/tabhouse` 的 `main` 工作区存在用户既有未提交改动（`src-tauri/src/mcp_server.rs` 与 11 个 `src/i18n/locales/*.json`），与本分支的 11 个 locale 文件存在重叠；按 `merge-guide.md` 规则暂不覆盖 `main` 工作区，待用户确认处理方式（先提交 `main` 上这 12 个 MCP 改动，或暂存后再合入）后执行本地合并。

## #364 新开配置过 Cloudflare/Turnstile 与真实业务验收（2026-12-23）

### 测试环境与边界

- 宿主：基于 `main`（`55beb9b9`）构建独立隔离测试包 `Tabhouse Stage 364.app`（Bundle ID `com.tabhouse.stage364`，构建日志 `logs/20261223-095954-stage364-tabhouse-build.y5dBA1` exit 0，ad-hoc 签名严格校验通过）；独立数据根 `/Volumes/TabhouseBuild/tabhouse-engine/test-runs/stage364-xoM9rE`（本地 API 端口 `52453`），**未设置** `TABHOUSE_DEV_ENGINE_VERSION`，全程走正式受管内核路径。生产 `/Applications/Tabhouse.app` 与 `~/Library/Application Support/Tabhouse/` 全程未动。
- 内核：将阶段 1 交付的独立公证候选 `artifacts/engine-159-release-r1`（`159.0.8154.59`，`spctl` 返回 `accepted / source=Notarized Developer ID`，`codesign --verify --deep --strict` exit 0，`engine-manifest.json` SHA256 `96c516e5b36bff6b270f0d03d33ac5cd38bf1961f7f32d7b3f2622749cacce65`，489 文件逐项 SHA256 核验通过）安装并激活至隔离根 `data/binaries/wayfern/159.0.8154.59/`。
- 范围：按用户确认，本轮不注册或登录真实/测试账号，聚焦非登录态访问、匹配地区住宅代理（复用本地 IPFoxy LA 桥接 `127.0.0.1:17892`，出口脱敏 `198.65.38.x` / AS2914 US-CA）下全套 Claude/GPT/Cloudflare/Turnstile/指纹检测站、国内创作者平台（B站、抖音）与本地 API/MCP/CDP 自动化及重启持久化；严格遵守不点击、不绕过任何 CAPTCHA / Turnstile 交互质询的红线。

### 海外住宅代理出口与全套检测结果（新开配置 `geoip: true`）

- 默认版本与环境对齐：新开持久化配置不指定版本号，宿主自动选用 `159.0.8154.59`；CDP `/json/version` 为 `Chrome/159.0.8154.59`、`uaFullVersion=159.0.8154.59`、`platformVersion=26.5.2`；启动参数自动携带 `--disable-spoofing=canvas`、`--webrtc-ip-handling-policy=disable_non_proxied_udp`、`--timezone=America/Los_Angeles`、`--lang=en-US`、`--accept-lang=en-US,en`、`-AppleLanguages`、`--proxy-pac-url=`；`navigator.webdriver=false`、`fakeShadowRoot=false`、WebGL 为真实 `Apple M5`（`MAX_SAMPLES=8`）；`Intl.DateTimeFormat` 时区与出口 GeoIP（`America/Los_Angeles`）完全一致，重启前后指纹与区域完全一致；MCP `list_tabs` 与本地 API 均通过。

| 站点 / 项 | 实测结果（`159.0.8154.59` Release + IPFoxy US-CA） | 结论 |
| --- | --- | --- |
| `ip.net.coffee/cloudflare/` | 风险指数 **0 / 100（环境干净）**；**Turnstile 非交互模式 PASS ✅（80 ms，智能无感通过）**；**Turnstile 托管模式 PASS ✅（47 ms，智能无感通过）**；LAX 节点，HTTP/2 · TLS 1.3 · `X25519MLKEM768` | **通过** |
| `ip.net.coffee/claude/` | **100 极度纯净**（家庭住宅 IP / ISP）；VPN/Proxy/Tor/Crawler 未检测到；DNS 无泄露（Google US）；WebRTC 无泄露；时区一致 `America/Los_Angeles`；语言一致 `en-US, en`；`claude.ai` 197 ms 正常；WebGL `Apple M5` | **通过** |
| `ip.net.coffee/gpt/` | **100 极度纯净**；`chatgpt.com` 193 ms 正常；DNS 无泄露（Cloudflare US）；WebRTC 无泄露；时区/语言一致 | **通过** |
| `ip.net.coffee/ip/` | **100 极度纯净**；美国原生家庭住宅 IP；TikTok 10/10、社媒运营 10/10、AI 应用 10/10 | **通过** |
| `ip.net.coffee/webrtc/` | `✓ WebRTC 已禁用或未暴露，没有泄露` | **通过** |
| `pixelscan.net/fingerprint-check` | **`Your Browser Fingerprint is consistent`**；`Chrome 159.0.0.0 on Mac OS`；`United States / Los Angeles`；**`No proxy detected`**；**`No masking detected`**；**`No automated behavior detected`**；Font hash `24d9fa4d...` 与真实 Chrome 一致 | **全绿通过** |
| `iphey.com/` | **`100 MX SCORE` / `Your Digital Identity Looks Trustworthy`**；`BROWSER: Chrome`、`LOCATION: United States`、`HARDWARE/SOFTWARE: Everything is fine`（6.91s 完成，零崩溃） | **全绿通过** |
| `browserscan.net/` | **`Browser fingerprint authenticity: 100%`**；`Proxy: No`、`Bot Detection: No`、`WebRTC: disabled`、`IP Time Zone = Time Zone = America/Los_Angeles`、`Languages: en-US,en`、`Apple M5` / `Canvas 40621E9F` / `WebGL Report 6CB17264` / `Audio 114F3E9E` 全对齐 Chrome | **全绿通过** |
| `browserleaks.com/{webrtc,dns,tls,webgl}` | WebRTC `✔ No Leak`（本地/公网均为 `-`）；DNS `34 Servers, 2 ISP (Google/Cloudflare), 1 Location (US Los Angeles)` 零国内 DNS 泄露；TLS `JA4=t13d1517h2_8daaf6152771_cb7bf5808d99`（TLS 1.3 + `X25519MLKEM768`）；WebGL `Apple M5` 哈希与 Chrome 一致 | **通过** |
| `abrahamjuliot.github.io/creepjs/` | `0% headless`、`0% stealth`、`America/Los_Angeles`、`en-US`、`Apple M5`、`Google Chrome 159 (159.0.8154.59) / macOS 26.5.2 arm_64` | **通过** |
| `fuck-claude.com/` | **18 / 100（Low）**：时区 +0、语言 +0、Intl +0、偏移 +0；仅 macOS 自带中文字体（PingFang SC 等）+18，与此前真实 macOS Chrome / 1.0.0 基线一致 | **正常（符合基线）** |
| `checkcc.org/` | **58%**（与此前 IPFoxy 1.0.0 基线完全一致）：时区/语言/Intl/WebRTC 全 +0；仅 macOS 自带中文字体 +16、Apple Emoji +1 与站点自身 IP 情报项 | **正常（符合基线）** |
| `chatgpt.com/`（非登录态） | 正常加载首页与登录/注册入口（`ChatGPT: Chat, Work, Create & Code with AI`），无 Cloudflare 阻断 | **通过** |
| `claude.ai/login`（非登录态） | 4.05s 观测到 Cloudflare `Performing security verification`（`Just a moment...`）；按红线立即停止且未点击/等待/绕过。结合 `claude-env/dmit-tabhouse/evidence/turnstile-control.txt` 记录，该路由在同出口原生 Chrome 上同样触发托管质询，属站点/出口路由策略 | **已记录（未绕过）** |
| `ping0.cc/`、`ip.net.coffee/dns/` 按钮页 | `ping0.cc` 8s 观测为空白页（未完成）；`ip.net.coffee/dns/` 点击快速测试后 1/5 未跑完，DNS 泄露结论已由 `net_coffee_claude`/`gpt` 与 `browserleaks/dns`（34 台全 US-LA）充分覆盖 | **未完成项已登记** |

### 国内创作者平台、持久化与 API/CDP 自动化（新开直连配置）

- 证据：`test-runs/stage364-xoM9rE/evidence/domestic-baseline-20261223-101010/result.json`（日志 `logs/20261223-101010-stage364-domestic-baseline.WMArBO`，exit 0）。
- 直连 `donut-proxy` 正确绑定物理网卡 `en0`；新开配置默认版本 `159.0.8154.59`、`canvasNoise=false`、`webdriver=false`、`fakeShadowRoot=false`、`Apple M5`、`webrtcCandidates=[]`。
- 公开页与创作者登录入口均正常渲染且无滑块/盾阻断：`bilibili.com`、`member.bilibili.com`（跳转 `passport.bilibili.com/login`）、`douyin.com`（首页视频流正常渲染）、`creator.douyin.com`（创作者中心登录页完整渲染）。
- 自动化与持久化：MCP `initialize` + `tools/list`（135 工具）+ `list_tabs`、本地 REST API 创建/启动/批量停止（`POST /v1/profiles/batch/stop`）、CDP 导航与读写稳定；重启后 `localStorage` 标记与 `Network.setCookie` 写入的 `HttpOnly/Secure` Cookie 值均 100% 保持（`COOKIE_ROUNDTRIP_MATCH: True`）。

### 实测暴露的问题、根因定位与针对性修复

- **发现问题**：隔离宿主日志 `TabhouseDev.log` 在每次重启 `159.0.8154.59` 新开配置时触发误报：
  `[cookie_health][ERROR] Cookie store before launch ... key=mock_keychain ... undecryptable=67 undecryptable_tags=v11:67 oldest_ok=false newest_ok=false`。
- **根因定位**：
  - 核对 Chromium 159 源码 `chrome/browser/browser_process_impl.cc:1703-1721`：macOS 启用 `features::kKeychainKeyProviderUserDataDirProtection`，当使用自定义 `--user-data-dir`（Tabhouse 所有配置均如此）时，浏览器改用 `KeychainKeyProvider("v11", salt="pepper")`（PBKDF2-HMAC-SHA1 1003 次迭代）加密 Cookie，并为旧 `v10` 注册 `UnavailableKeyProvider("v10")`（这也是不直接迁移旧 148 Profile 的关键底层原因）。
  - 实测读取本轮 `159` 配置的 `Default/Cookies`（50 条 `v11` 加密记录）：`PBKDF2(b"mock_password", b"pepper", 1003)` 解密并通过 SHA-256(host_key) 校验 **50/50（100%）**，而原 `os_crypt.rs` 对 `v11` 仅按 Linux 格式（`saltysalt` / 1 次迭代）派生导致 **0/50**；同时 `CookieManager::get_chrome_encryption_key` 在 macOS 无 `os_crypt_key` 文件时未回退 `MOCK_KEYCHAIN_PASSWORD`，导致离线 Cookie 导出无法解密。
- **针对性修复**（宿主 Rust 层，不改内核）：
  - `src-tauri/src/profile_import/os_crypt.rs`：新增 `MAC_CUSTOM_DIR_SALT = b"pepper"`、`derive_key_with_salt` 与 `decrypt_candidates(contents, tag)`，使 `v11` 同时兼容 Linux（`saltysalt`/1）与 macOS Chromium ≥159 自定义目录（`pepper`/1003）；
  - `src-tauri/src/cookie_health.rs`、`src-tauri/src/cookie_manager.rs`、`src-tauri/src/agent_tasks/logins.rs`：改用 `os_crypt::decrypt_candidates`，并在 macOS 无 `os_crypt_key` 时由 `CookieManager::get_chrome_encryption_key` 回退 `MOCK_KEYCHAIN_PASSWORD`；
  - `src-tauri/src/profile_import/os_crypt_tests.rs` 与 `src-tauri/src/cookie_health.rs`：新增 macOS Chromium 159 `v11`（`pepper`/1003）单元测试。
- **遗留边界**：
  - 本轮按用户要求仅验证非登录态与无感过盾，未实际登录 ChatGPT/Claude/抖音/B站账号；后续实际小号登录后如需验证登录态保持，可直接在隔离/新开配置中复测。
  - `src-tauri/src/engine.rs` 对 macOS 新配置仍从 `[8, 10, 12, 8, 10, 14]` 随机选取 `hardwareConcurrency`（本轮海外配置抽到 8 核 / 8 GB，与真实 M5 10 核 / 16 GB 不同）；Pixelscan/Iphey/BrowserScan 均已 100% 通过，未因此触发风控，暂不修改生成策略。

### 验证台账（#364，原始退出码）

| 验证项 | 原始退出码 | 证据 / 说明 |
| --- | --- | --- |
| 隔离宿主构建 `Tabhouse Stage 364.app` + ad-hoc 签名 | 0 | `logs/20261223-095954-stage364-tabhouse-build.y5dBA1`；`codesign --verify --deep --strict` 通过 |
| 公证内核 `engine-159-release-r1` 校验安装到 `stage364-xoM9rE` | 0 | `spctl` `Notarized Developer ID`、489 文件 SHA256 全匹配 |
| 国内基线 + 重启持久化 + API/MCP/CDP 自动化 | 0 | `logs/20261223-101010-stage364-domestic-baseline.WMArBO`、`test-runs/stage364-xoM9rE/evidence/domestic-baseline-20261223-101010/result.json`；`COOKIE_ROUNDTRIP_MATCH: True` |
| 海外 IPFoxy 套测（18 站点 + 重启一致性） | 0 | `logs/20261223-101132-stage364-overseas-suite.oAuEz8`、`logs/20261223-101635-stage364-overseas-followup.DigZYo`、`test-runs/stage364-xoM9rE/evidence/overseas-final-verify-20261223-101922/` |
| 受改 Rust 模块单测（`cookie_health` / `os_crypt` / `cookie_manager` / `logins`） | 0 | 57 passed / 0 failed（含 macOS Chromium 159 `v11`/`pepper` 回归测试） |
| `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings -D clippy::all`、`pnpm lint:js`、`typos .`、`git diff --check` | 0 | 全通过 |
| 隔离 HOME `cargo test --lib`（去代理环境） | 101 | 2065 passed / 1 failed（既有 TUN 环境 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`）/ 6 ignored |
| 前端/脚本单测套件（除既有 `test:xray-packaging` 外全部套件） | 0 | 全通过 |

## #367 真实 Mac 官网 SKU 档位表与硬件参数联动（2026-12-23）

### 目标与设计

- 解决此前 macOS 新建配置中 CPU 核数（宿主独立抽 `[8,10,12,8,10,14]`）、内存（内核 `fingerprint % 3` 盲抽 `{8,16,32}`）与 GPU（直接暴露本机 `Apple M5`）各自割裂、拼出 Apple 官网不存在机器（如 `Apple M5 + 8核 + 8GB` 或 `14核 + 8GB`）的问题。
- **宿主 SKU 档位表与持久化**：
  - 新增 `src-tauri/src/mac_sku.rs`（注册于 `src-tauri/src/lib.rs`），定义 **46 档** Apple 官网真实在售/曾售 Apple Silicon MacBook SKU，完整覆盖 **M1 / M2 / M3 / M4 / M5 × Base / Pro / Max** 共 15 款芯片；每档绑定 `hardwareSku`、`hardwareModel`、`hardwareChip`、`gpuProfile`（`apple-m1`..`apple-m5-max`）、`hardwareConcurrency`、`unifiedMemoryGb`、`deviceMemory`（精确按 Chromium 159 `ApproximatedDeviceMemory` 规则映射：`8→8`、`16/18/24→16`、`32/36/48/64→32`）、`webglVendor`、`webglRenderer`、`webglMaxSamples`（Apple7/8 M1–M2 为 `4`，Apple9/10 M3–M5 为 `8`）、`webgpu_atomic_vec2u_min_max`（Apple7 M1 为 `false`，Apple8–10 M2–M5 为 `true`）及默认 Retina 逻辑屏幕参数（`1440×900`/`1470×956`/`1512×982`/`1710×1107`/`1728×1117 @ 2x`）。
  - 改造 `src-tauri/src/engine.rs` 与 `src/types.ts`：`generate_device("macos", ...)` 经 SplitMix32 加权抽签整套 SKU 并持久化所有硬件字段；`launch_switches` 新增传递 `--fingerprint-device-memory=<bucket>` 与 `--fingerprint-gpu=<slug>`；无这些字段的旧配置完全不传新开关，不静默改写旧配置身份。
- **Chromium 159 内核硬件声明同步改造**（基于 `patches/159-stage343-fp-fix-r1`，同一 `feb46ee808abee961e9321277b70b55697d3f8ad` / V8 `f2f87d7723b08e31fde6cca9148937ce907309cf`）：
  - `components/ungoogled/ungoogled_switches.{h,cc}`、`content/browser/renderer_host/render_process_host_impl.cc`：新增并透传 `--fingerprint-device-memory` 与 `--fingerprint-gpu`，新增 `switches::GetFingerprintDeviceMemoryGB()`（量化至桌面 `{2, 4, 8, 16, 32}`）。
  - `third_party/blink/renderer/core/frame/navigator_device_memory.cc`、`content/browser/client_hints/client_hints.cc`、`third_party/blink/renderer/core/loader/frame_fetch_context.cc`：移除 `fingerprint % 3` 盲抽逻辑；有 `--fingerprint-device-memory` 时在主线程、`WorkerNavigator` 与 HTTP `Sec-CH-Device-Memory` / `Device-Memory` Client Hints 全链路返回同一值，未传时回落原生 `ApproximatedDeviceMemory`（保护旧配置）。
  - `third_party/blink/renderer/core/frame/navigator_concurrent_hardware.cc`：改用非抛异常的 `base::StringToUint`/`StringToUint64` 解析参数。
  - `components/ungoogled/webgl_config_data.h`、`third_party/blink/renderer/modules/webgl/webgl_fingerprint.{h,cc}`、`webgl2_rendering_context_base.cc`：将原 2 组旧 macOS GPU 表替换为 15 款 Apple Silicon 真实 ANGLE Metal 配置表（修正原 `Apple M4` 的 `MAX_SAMPLES=4` 为 `8`）；当显式传入 `--fingerprint-gpu=<slug>` 时即便是同平台 macOS 也按对应 SKU 声明 WebGL1/2 渲染器与参数上限，并同步裁剪 `getInternalformatParameter(..., GL_SAMPLES)` 使其不大于 `MAX_SAMPLES`；未传 `--fingerprint-gpu` 时保留 #343 原生直通。
  - `third_party/blink/renderer/modules/webgpu/gpu_adapter.cc`：按 `GetActiveMacGpuProfileFromCommandLine()` 对齐 WebGPU `GPUAdapter` 特性（M1/Apple7 隐藏 `atomic-vec2u-min-max`，M2–M5 保留）与开发者模式 `description_`，消除 WebGL 与 WebGPU 在主线程/Worker 中的硬件矛盾。
  - 屏幕尺寸说明：SKU 已将默认 Retina 逻辑屏幕与缩放比持久化进配置档案，但本阶段不强行伪造 `screen.width/height`（避免与实际 macOS 窗口/CSS media 冲突，留待 #368 评估窗口/屏幕差异化策略）。

### 补丁、候选产物与隔离验证

- **补丁导出**：`patches/159-stage367-mac-sku-r1/`（705 文件，SHA256 `5be6cd3bad2b04124627103d16cf424b97e22ed4cbae4d6f592c5a4d6eea0c38`），fuzz-0 干净重放 `all_target_bytes_equal=true`（`logs/20261223-105819-engine367-export-port.Lgma9S` exit 0），`apply-ported-source.py` 705 文件哈希核验通过（`logs/20261223-105848-engine367-apply-verify.ZTLUaC` exit 0）；`inputs/manifest.json` 已更新指向该补丁。
- **独立发布态构建与候选**：`out/TabhouseRelease` 增量编译 exit 0（`logs/20261223-105905-chromium-release-build.szDtiC`，2m41s）；本地 ad-hoc 签名与 `--version` 预检 exit 0（`logs/20261223-110204-engine367-release-sign.WZitXt`，顺手修复 `sign-engine-release.py` 在 `--ad-hoc` 模式下仍加 Hardened Runtime `library` 标志触发非平台 Team ID 校验的问题）；产物记录 `evidence/engine367-release-artifact.json` 与 Ed25519 签名候选 `artifacts/engine-159-stage367-r1`（489 文件 / 5 符号链接，`engine-manifest.json` SHA256 `6faa6aa07142658d5fc4e0657b70114884f10bdf05a4a2863b9ea1c1813fa470`；未走 Apple 公证，正式发布前公证留待阶段 3 统一进行）。
- **隔离宿主多配置 SKU 验收**（`Tabhouse Stage 367.app` + 独立根 `test-runs/stage367-SitGCz`，脚本 `scripts/stage367-sku-verify.py`，日志 `logs/20261223-111101-stage367-sku-verify.HoaPp4` exit 0，证据 `test-runs/stage367-SitGCz/evidence/sku-verify-20261223-111102/result.json`）：
  - 6 组新开持久化 macOS 配置分别抽中 `mba13-m2-8c-16g`（Apple M2 / 8c / 16GB / MSAA4）、`mbp16-m4max-16c-64g`（Apple M4 Max / 16c / 32GB / MSAA8）、`mbp16-m2pro-12c-32g`（Apple M2 Pro / 12c / 32GB / MSAA4）、`mba13-m1-8c-16g`（Apple M1 / 8c / 16GB / MSAA4）、`mba13-m5-10c-16g`（Apple M5 / 10c / 16GB / MSAA8）、`mbp14-m2pro-10c-16g`（Apple M2 Pro / 10c / 16GB / MSAA4），零不可能组合；
  - 2 组重启前后全量硬件指纹 100% 精确一致，且 HTTP `Sec-CH-Device-Memory` / `Device-Memory` 与 `navigator.deviceMemory` 完全匹配；
  - 四代显式矩阵（M1 / M2 / M4 Pro / M5 Max）主线程、iframe、Worker（含 OffscreenCanvas WebGL2 与 Worker WebGPU）全部一致，`M1` 正确隐藏 `atomic-vec2u-min-max` 且 `getInternalformatParameter(SAMPLES)=[4, 2]`，`M4 Pro`/`M5 Max` 保留 `[8, 4, 2]`；
  - 旧配置回归（`seed=3` 无新字段）未传 `--fingerprint-device-memory`/`--fingerprint-gpu`，返回原生 16 GB 与 `Apple M5`（已彻底消除旧 `seed % 3` 盲抽 8 GB）；测试后 0 残留 Profile。

### 指纹基准与项目验证台账（#367，原始退出码）

| 验证项 | 原始退出码 | 证据 / 说明 |
| --- | --- | --- |
| 本地指纹基准 `stage367-fp-benchmark.py`（`cand-m4pro`/`cand-m1`/`cand-m2`/`cand-legacy`/`chrome-noauto`） | 0（5 用例全过） | `logs/20261223-123000-fp367-local-and-ext.4bq813` / `evidence/fp367-bench-20261223-123000/`：全部 `totalLies=0`、`fakeShadowRoot=false`、`clientRectsLied=false`、`sannysoft_failed={}`、`botd.bot=false`、跨线程 100% 一致；3 档 SKU 产生 3 个不同 FingerprintJS `visitorId`，`cand-legacy` 与 `chrome-noauto` `visitorId` 完全一致 |
| 外部基准 `fp367-ext-only`（`127.0.0.1:7897`，`cand-m4pro`/`cand-m1`/`cand-legacy`） | 0 | `logs/20261223-123347-fp367-ext-only.2oE8DA` / `evidence/fp367-ext-20261223-123347/`：**Iphey** 三档全 `100 MX SCORE / Trustworthy / HARDWARE Everything is fine`（分别识别 `Apple M4 Pro` / `Apple M1` / `Apple M5`）；**BrowserScan** 三档全 `Browser fingerprint authenticity: 100%`；**CreepJS 上游** 三档全 `0% headless / 0% stealth`，各自对应正确核数/内存/GPU 且产出 3 个不同 `FP ID` |
| 外部 Pixelscan 后台隐藏复核（`open -n -g -j`，`cand-m4pro`/`cand-m1`） | 0 | `evidence/fp367-pixelscan-bg-20261223-123823/summary.json`：两档均 `consistent`、`No proxy detected`、`No masking detected`、`No automated behavior detected` |
| Rust 单元单测 `mac_sku` + `engine::tests` | 0 | 54 passed / 0 failed（覆盖 46 档不变量、禁止不可能组合、权重全覆盖、新/旧配置开关） |
| `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings -D clippy::all`、`pnpm format:js`、`pnpm lint:js`、`typos .`、`git diff --check` | 0 | 全通过 |
| 隔离 HOME `cargo test --lib`（去代理环境） | 101 | 2072 passed / 1 failed（既有 TUN 环境 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`）/ 6 ignored |
| `pnpm test` | 1 | 唯一失败仍为既有 `src-tauri/download-xray.test.mjs` portable license 断言；其余全部前端/脚本套件通过 |

### 交接边界与留给 #368/#369 的事项

- 本阶段构建的 `artifacts/engine-159-stage367-r1` 为本地 ad-hoc 签名候选（`spctl_ok=False`），未覆盖已公证的 `artifacts/engine-159-release-r1`，等 #368/#369 收口后再统一做 Developer ID 签名与 Apple 公证。
- 已记录用户的防打扰约定：后续测试脚本非视觉检查一律 `--headless`，必须有窗口的外部检测站优先采用 `open -n -g -j` 后台隐藏运行（已实测 Pixelscan 完整出结果且不抢桌面焦点）或在独立闲置桌面（如桌面 8）执行。
- 本阶段未改生产真实 Profile/seed/Cookie，未推送或打标签发布。

## #368 低破绽多号伪装策略与检测站过盾 A/B 实测（2026-12-23）

### 1. #231 新版 Canvas 扰动 A/B 实测与根因定位

- **测试方式**：脚本 `/Volumes/TabhouseBuild/tabhouse-engine/scripts/stage368-canvas-ab.py`（日志 `logs/20261223-124834-stage368-canvas-ab.zopbEE`、`logs/20261223-125238-stage368-turnstile-ab.kICaCs`；证据 `evidence/stage368-canvas-ab-20261223-124835/`、`evidence/stage368-turnstile-ab-r1/`）。全程使用隔离 `donut-proxy` 桥接本地 IPFoxy LA（`127.0.0.1:17892`，凭据仅经环境变量注入且不落盘）+ `open -n -g -j` 后台隐藏启动（零弹窗、零抢焦点）；A/B 两组固定同一 SKU（`apple-m4-pro` / `14c` / `16GB` / `seed=230368`），仅切换 `--disable-spoofing=canvas`。

| 检测项 / 站点 | Group A（`canvas_off`，默认） | Group B（`canvas_on`，#231 新版） |
| --- | --- | --- |
| `ip.net.coffee/cloudflare/` Turnstile 非交互 | **PASS ✅（46 ms）** | **PASS ✅（54 ms）**（600010 已消失） |
| `ip.net.coffee/cloudflare/` Turnstile 托管 | **PASS ✅（45 ms）** | **PASS ✅（61 ms）** |
| `pixelscan.net/fingerprint-check` | **`consistent` / `No masking detected`** | **`inconsistent` / `Masking detected`** |
| `iphey.com/` | `100 MX SCORE` / `Trustworthy` | `100 MX SCORE` / `Trustworthy` |
| `browserscan.net/` | `100%` | `100%` |
| `abrahamjuliot.github.io/creepjs/` | 干净（`rendering:` 空，0 Canvas Lies） | **`2% rgba noise`** + `getImageData: pixel data modified` |
| 抖音 / B站（首页与创作者中心登录页） | 正常渲染无阻断 | 正常渲染无阻断 |
| 本地纯色读回探针（64×64 纯色 + 1×1 `(100,150,200)`） | `solidChanged=0`、`pixel1x1_tampered=false` | `solidChanged=11`、`origin3x3Changed=7`、`[101,151,201,255]` |

- **根因定位与定性**：
  - #231 修复 `measureText` 宽度归零与读回分块/不透明语义后，Cloudflare Turnstile 600010 已不再触发；
  - 但 `StaticBitmapImage::ShuffleSubchannelColorData` 仍会在 `getImageData` 读回时改写非纯黑/非纯白像素（含 3×3 原点锚定区），破坏 Canvas2D「写入已知像素后读回精确相等」的基本不变量，直接命中 CreepJS `getPixelMods()`（20×20 已知随机 RGB 读回）与 `KnownImageData.BLINK`（2×2 弧线抗锯齿查表）以及 Pixelscan 同类像素完整性探针；
  - 任何对 `getImageData`/导出像素注入读回扰动的做法都会在已知像素/低熵几何校验上留下可测信号。因此 **维持默认关闭（`canvasNoise: false` / `--disable-spoofing=canvas`），并在 #369 中明确归类为「高风险可选项」**（需提示可能触发 Pixelscan Masking detected / CreepJS Lies）。

### 2. 低破绽多号差异化维度评估与最终策略

| 维度 | 评估结论与依据 | 本阶段实现 |
| --- | --- | --- |
| **真实 Mac SKU 硬件联动**（#367） | 46 档 M1–M5 × Base/Pro/Max，CPU / `deviceMemory` / HTTP CH / WebGL1-2 / WebGPU 全链路自洽，0 Lies | 已落地并保留 |
| **可选字体子集（不删必带系统字体）** | 经本机 CoreText 逐目录核查：`/System/Library/Fonts/`（38 族）+ `Supplemental/`（138 族，含 `Arial Unicode MS` / `Songti`）+ `Reserved`（`PingFang` 4 族）共 180 族为必带字体（CreepJS 18 项 `MacOSFonts` 全部位于其中，绝不可动）；`/System/Library/AssetsV2/com_apple_MobileAsset_Font8/` 中有 **66 族纯按需下载 Apple 官方 CJK 可选字体**，与 180 族必带字体 100% 不相交且 **0 前缀冲突**。不同真实 Mac 按语言包自然拥有其不同子集 | **已实装**：`--fingerprint-font-subset=<0..63>` 控制 6 组 66 族 Apple MobileAsset 可选字体（SC 书刊/艺术、TC 书刊/艺术、JP、KR），宿主持久化 `optionalFontMask`（16 种真实组合），绝不触碰必带系统字体 |
| **屏幕与工作区规格** | #367 已持久化 5 档 Retina 逻辑分辨率（`1440×900`/`1470×956`/`1512×982`/`1710×1107`/`1728×1117`）。核查 Blink 源码确认 `Screen::GetRect` 与 `MediaValues::CalculateDeviceWidth/Height` 均在 web 暴露层读取尺寸；在不改写 `WidgetBase::screen_infos_`（不破坏合成器/原生弹窗）的前提下，两处共享同一开关解析器即可实现 `window.screen` 与 CSS `matchMedia('(device-width/height)')` 100% 一致，且按真实 MacBook 刘海（37px）/非刘海（25px）与 Dock（0/56/66/74px）生成 `availTop`/`availHeight`（恒满足 `availHeight < height`，不触发 CreepJS `noTaskbar`），`devicePixelRatio` 保持真实不造假 | **已实装**：`--fingerprint-screen-width` / `--fingerprint-screen-height` / `--fingerprint-screen-avail-top` / `--fingerprint-screen-avail-height`，宿主持久化 `screenAvailTop`/`screenAvailHeight`，旧配置无字段时不传开关 |
| **Audio（`OfflineAudioContext`）** | CreepJS `hasFakeAudio()` 校验静音恒零、`AnalyserNode` 校验未连接恒 `-Infinity`、`binsSample === copySample` 且 `sampleSum` 校验物理一致性；注噪有直接触发音频篡改检测风险 | **保持原生**（不注入合成 Audio 噪声） |
| **MediaDevices（`enumerateDevices`）** | Chromium 159 授权前已按规范折叠为每类至多 1 台（`audioinput`/`videoinput`/`audiooutput`）且 ID/label 为空，恰好符合所有 MacBook 内置麦/摄/扬声器；授权后 `deviceId`/`groupId` 由各 Profile 独立 `Preferences` 中的 `media_device_id_salt` 自动隔离且跨重启稳定 | **保持原生**（无需人为增删设备数） |
| **ClientRects** | 随机坐标偏移直接触发 CreepJS `Element.getClientRects: ["unknown ghost dimensions"]`（Lies=1） | **明确不重新引入**（维持同平台关闭） |

### 3. 代码改动、补丁导出与候选产物

- **宿主改动**（`src-tauri/src/mac_sku.rs`、`src-tauri/src/engine.rs`、`src/types.ts`）：
  - `mac_sku.rs` 新增 `mac_screen_workspace_for_seed`（按非刘海 25px / 刘海 37px 菜单栏 + 4 档真实 Dock 高度生成 `availTop`/`availHeight`）与 `select_optional_font_mask_for_seed`（16 种真实 Apple MobileAsset 可选字体组合，0..63）；
  - `engine.rs` 在新建 macOS 配置时持久化 `screenAvailWidth`/`screenAvailTop`/`screenAvailHeight`/`optionalFontMask`，并在 `launch_switches` 仅当存在对应字段时输出 `--fingerprint-screen-*` 与 `--fingerprint-font-subset`（旧配置无字段完全透传原生，方便 #369 区分「纯净模式」与「多号伪装模式」）；`src/types.ts` 同步补充字段类型。
- **内核改动**（基于 `patches/159-stage367-mac-sku-r1`，同一 `feb46ee8` / V8 `f2f87d77`）：
  - `components/ungoogled/ungoogled_switches.{h,cc}`、`content/browser/renderer_host/render_process_host_impl.cc`：新增并透传 `--fingerprint-screen-avail-top`、`--fingerprint-screen-avail-height`、`--fingerprint-font-subset`，提供共享解析器 `GetFingerprintScreenOverride()` 与 `GetFingerprintFontSubsetMask()`（均受 `--disable-spoofing` 门控）；
  - `third_party/blink/renderer/core/frame/screen.cc`、`third_party/blink/renderer/core/css/media_values.cc`：同源接入 `GetFingerprintScreenOverride()`；
  - `third_party/blink/renderer/platform/fonts/font_cache.cc`：新增 macOS 同平台可选 MobileAsset 字体过滤表 `GetMacOptionalFontPackBit`（6 组 66 族，不碰必带字体）。
- **补丁与候选产物**：
  - 新补丁：`patches/159-stage368-multi-profile-r1/`（707 文件，SHA256 `edb090efd7d55467fedec48d54f4827eda0645f1e95cfa5e9091a9bdd3490c87`），fuzz-0 干净重放 `all_target_bytes_equal=true`（`logs/20261223-130603-engine368-export-port.5C2MCw` exit 0），`apply-ported-source.py --verify-only` exit 0（`logs/20261223-130605-engine368-apply-verify.K3mHQP`），`inputs/manifest.json` 已更新指向该补丁；
  - 增量构建与独立候选：`logs/20261223-130207-chromium-release-build-stage368.1gJo8A`（2m51s，exit 0）、`sign-engine-release.py --ad-hoc` exit 0、`evidence/engine368-release-artifact.json`（489 文件 / 5 符号链接 / `executable_sha256=619e3c13fe9abf33e118a78bd40330c7e14847aabfe5dc78c849d9076b4e7685`）、独立候选 `artifacts/engine-159-stage368-r1`（`engine-manifest.json` SHA256 `02cd1a1e409d19d04f0086d8418c94d04439f80c9337f300401ebf5c8d87b110`；已公证的 `artifacts/engine-159-release-r1` 保持不动）。

### 4. 多配置两两对比、重启稳定性与全套验证台账（#368，原始退出码）

- **4 档多配置两两对比 + 同 SKU 对照 + 重启 + 外部全站终验**：脚本 `scripts/stage368-multi-profile-verify.py`，日志 `logs/20261223-131109-stage368-multi-profile-final.Z097J7`，证据 `evidence/stage368-verify-final/summary.json`，**原始退出码 `0`、`failures=[]`**：
  - **本地 6 组用例（`--headless=new`）**：`p1_m1_air`（M1 / 1440×900 / ah=809 / mask=0x00）、`p2_m2_air`（M2 / 1470×956 / ah=863 / mask=0x03）、`p3_m4pro_14`（M4 Pro / 1512×982 / ah=879 / mask=0x10）、`p3b_m4pro_14_alt`（同 M4 Pro SKU / ah=945 / mask=0x00）、`p4_m5max_16`（M5 Max / 1728×1117 / ah=1080 / mask=0x33）、`legacy_native`（原生直通）：
    - 全部达成 `CreepJS totalLies=0`、`fakeShadowRoot=false`、`clientRects.lied=false`、`screen.lied=false`、`fonts.lied=false`、`MacOSFonts=18/18`、`audio noise=0`、`matchMedia(device-width/height/resolution)=true`、Sannysoft 0 失败、BotD `bot=false`；
    - 4 档主配置产生 **4 个两两不同的 FingerprintJS `visitorId`**（`b36e96bc...` / `16884fb5...` / `5c185071...` / `11df3e84...`），且同 SKU 对照组 `p3` vs `p3b` 同样产生不同 `visitorId`（`5c185071...` vs `094d3aa5...`）；
    - `p1_m1_air` 与 `p3_m4pro_14` 重启前后 `visitorId`、CreepJS screen/WebGL/navigator hash 与可选字体命中数 100% 精确一致。
  - **外部 3 档配置实测（隔离 `donut-proxy` + IPFoxy LA，`open -n -g -j` 后台隐藏零弹窗）**：

| 配置 | Turnstile（非交互+托管） | Pixelscan | Iphey | BrowserScan（真实度 / 屏幕 / 可用区 / GPU / 字体数） | CreepJS 上游（`FP ID` / 状态） |
| --- | --- | --- | --- | --- | --- |
| `p1_m1_air`（mask=0x00） | **2/2 PASS ✅**（无 600010） | **`consistent` / `No masking detected`** | **100 / Trustworthy** | **100%** / `2880×1800` / `1440×809` / `Apple M1` / `339` | `94a96c1f...`（0% headless / 0% stealth / 18/51） |
| `p3_m4pro_14`（mask=0x10） | **2/2 PASS ✅**（无 600010） | **`consistent` / `No masking detected`** | **100 / Trustworthy** | **100%** / `3024×1964` / `1512×879` / `Apple M4 Pro` / `339` | `dd822de9...`（0% headless / 0% stealth / 18/51） |
| `p4_m5max_16`（mask=0x33） | **2/2 PASS ✅**（无 600010） | **`consistent` / `No masking detected`** | **100 / Trustworthy** | **100%** / `3456×2234` / `1728×1080` / `Apple M5 Max` / `342` | `6f640f56...`（0% headless / 0% stealth / 18/51） |

  - **国内平台**（`p3_m4pro_14`）：`bilibili.com`、`member.bilibili.com`、`douyin.com`、`creator.douyin.com` 均正常加载渲染无阻断。

| 项目验证项 | 原始退出码 | 说明 |
| --- | --- | --- |
| Canvas A/B 实测（`stage368-canvas-ab.py` + `stage368-turnstile-ab-r1`） | 0 / 0 | 完整实证 `canvas_on` 过 Turnstile 但触发 Pixelscan Masking + CreepJS `2% rgba noise` |
| 多配置终验 `stage368-multi-profile-verify.py --label stage368-verify-final` | 0 | 6 本地 + 2 重启 + 3 外部全站 + 4 国内站全过，`failures=[]`（首轮 `stage368-verify-20261223-130645` 退出码 2 仅因脚本 Turnstile 判定未等 `校验中` 结束，修正等待条件后复跑全绿） |
| Rust 单元单测 `mac_sku` (6) + `engine::tests` (49) | 0 | 55 passed / 0 failed |
| `pnpm format && pnpm lint && git diff --check`（含 biome / tsrs / clippy / typos） | 0 | 全通过 |
| 隔离 HOME `cargo test --lib`（去代理环境） | 101 | 2073 passed / 1 failed（既有 TUN 环境 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`）/ 6 ignored |
| `pnpm test` | 1 | 唯一失败仍为既有 `src-tauri/download-xray.test.mjs` portable license 断言；其余全部套件通过 |

### 交接边界与留给 #369 的事项

- 候选产物 `artifacts/engine-159-stage368-r1` 为本地 ad-hoc 签名候选（`spctl_ok=False`），已公证的 `artifacts/engine-159-release-r1` 未被覆写；#369 接入配置级伪装模式分级 UI/API 后，应基于最终补丁统一执行 Developer ID 签名与 Apple 公证。
- 配置级模式分级已具备完整底层开关边界：「高风控纯净模式」仅不传 `--fingerprint-gpu`/`--fingerprint-device-memory`/`--fingerprint-screen-*`/`--fingerprint-font-subset` 并传 `--disable-spoofing=canvas`（与旧配置兼容路径一致）；「同平台多号伪装模式」启用完整 SKU + 屏幕工作区 + 可选字体子集（默认仍关 `canvasNoise`）；`canvasNoise` 仅作为带明确风险警示的高级可选项暴露。
- 本阶段未碰生产真实 Profile/seed/Cookie，未推送或打标签发布。

## #369 配置级伪装模式分级产品化、正式公证与全套回归（2026-12-23）

### 1. 配置级伪装模式分级数据模型与后端联动

- **`src-tauri/src/engine.rs` & `src-tauri/src/mac_sku.rs`**：
  - 新增 `SpoofingMode` 枚举（`pure` 高风控纯净模式 / `multi_account` 同平台多号伪装模式，默认推荐 `multi_account`）与 `MacSkuInfo` 序列化视图、`list_mac_skus()`、`select_mac_sku_excluding()`、`apply_sku_to_device()`、`clear_sku_from_device()`；
  - `launch_switches_with_mode` 在 `pure` 模式下绝不发射 `--fingerprint-gpu` / `--fingerprint-device-memory` / `--fingerprint-screen-*` / `--fingerprint-font-subset`，并在同平台启动时将 `--fingerprint-hardware-concurrency` 锁定为本机真实逻辑核数（`host_cpu_cores()`），避免 Chromium 内核在带 `--fingerprint` 时回落 `((seed % 13) + 4) * 2` 伪造核数；`canvasNoise` 默认关闭（传 `--disable-spoofing=canvas`）且仍支持显式开启；
  - `generate_device_with_options` 与 `apply_spoofing_settings_to_device` 支持按模式生成/切换、指定 46 档官方 SKU 或 `"random"` 重新抽签（保留 `timezone` / `language` / `languages` / 坐标与 `canvasNoise`），非法模式/SKU 返回结构化错误码 `SPOOFING_MODE_INVALID` / `INVALID_MAC_SKU`；
  - **向后兼容**：旧版配置未写入 `spoofing_mode` 时，`WayfernConfig::reconcile_spoofing_fields` 在用户未主动修改伪装设置的情况下绝不改写其原有 `fingerprint` JSON，保护已登录配置指纹稳定。
- **`src-tauri/src/wayfern_manager.rs` / `src-tauri/src/settings_manager.rs` / `src-tauri/src/profile/{manager,patch}.rs`**：
  - `WayfernConfig` 新增可选字段 `spoofing_mode`、`hardware_sku`、`canvas_noise`，并同步进创建、更新与批量编辑（`ProfilePatch`）；
  - `AppSettings` 新增 `default_spoofing_mode`（默认 `"multi_account"`，反序列化与保存时自动归一化），作为新建配置的默认模式；
  - 新增只读 Tauri 命令 `list_mac_skus` 与 `preview_mac_sku_device`，同步登记至 `src-tauri/src/lib.rs` 与 `e2e/coverage-map.mjs`（两命令均为只读，不改动团队数据，故不在 `team_roles.rs::TEAM_DATA_COMMANDS` 中）。

### 2. 本地 REST API / OpenAPI、MCP 工具与多语言 UI

- **REST API & OpenAPI（`src-tauri/src/api_server.rs`）**：
  - `ApiProfile` 与 `ApiProfileFingerprintResponse` 新增可选字段 `spoofing_mode`、`hardware_sku`、`canvas_noise`；
  - `POST /v1/profiles`（`wayfern_config`）与 `PUT /v1/profiles/{id}` 均支持 `spoofing_mode` / `hardware_sku` / `canvas_noise`；
  - 新增 `PUT /v1/profiles/{id}/fingerprint`（`UpdateProfileFingerprintRequest`，支持切换模式、指定/随机重抽 SKU、开关 `canvas_noise`，运行中返回 409、非法参数返回 400）与 `GET /v1/mac-skus`（`ApiMacSkusResponse`，返回 46 档官方 SKU），全部同步登记 `ApiDoc` 并扩充 `openapi_documents_the_profile_fingerprint` 回归单测。
- **MCP 工具（`src-tauri/src/mcp_server.rs` & `src-tauri/src/mcp_toolsets.rs`）**：
  - 新增只读工具 `list_mac_skus`（归入 `fingerprint` 工具集，工具总数契约更新为 137）；
  - 扩展 `create_profile`、`get_profile_fingerprint`、`update_profile_fingerprint`、`bulk_update_profiles` 以完整支持 `spoofing_mode`、`hardware_sku`（含 `"random"`）与 `canvas_noise`。
- **界面与 11 语言文案（`src/components/{settings-dialog,create-profile-dialog,wayfern-config-form}.tsx`、`src/types.ts`、`src/lib/backend-errors.ts`、`src/i18n/locales/*.json`）**：
  - **设置页（Launches）**：新增「新建配置默认伪装模式」卡片（多号伪装推荐 vs 高风控纯净模式），自动保存；
  - **新建配置弹窗**：主界面直接展示紧凑「配置伪装模式」切换器，多号模式下在 macOS 支持自动抽签或自选 46 档官方 Mac SKU；
  - **编辑/指纹详情表单**（`WayfernConfigForm`，复用于 `ProfileInfoDialog` 与 `WayfernConfigDialog`）：顶部提供伪装模式切换、旧版配置直通提示、46 档官方 Mac SKU 下拉自选与「重新抽签 SKU」按钮及当前机型/硬件/Retina 工作区/可选字体掩码摘要；Canvas 噪声区域升级为默认关闭 + 明确的高风险警示（说明虽过 Turnstile 但仍会触发 Pixelscan Masking detected 与 CreepJS `2% rgba noise`）；
  - 全部 11 种语言（`de`/`en`/`es`/`fr`/`ja`/`ko`/`pt`/`ru`/`tr`/`vi`/`zh`）同步补齐 24 条新键与 2 条错误码文案，`test:i18n-parity` 与 `test:backend-errors` 全通过。

### 3. 正式 Developer ID 签名、Apple 公证与独立候选 `artifacts/engine-159-release-r2`

- 本阶段内核无需额外源码改动，直接基于 `patches/159-stage368-multi-profile-r1`（707 文件，SHA256 `edb090efd7d55467fedec48d54f4827eda0645f1e95cfa5e9091a9bdd3490c87`）已编译的 `out/TabhouseRelease/Chromium.app` 执行正式签名与公证：
  - `scripts/sign-engine-release.py`（日志 `logs/20261223-134950-engine369-release-sign-notarize.ievuex`，exit 0）：Developer ID + Hardened Runtime 签名全部 Mach-O 与子 Bundle，Apple 公证返回 **`Accepted`**（Submission ID `2c3f7e4e-ce8c-4ebc-b00d-7fba70841696`，日志 `evidence/notary-log-2c3f7e4e-ce8c-4ebc-b00d-7fba70841696.json`），`stapler staple/validate` 通过，`spctl --assess --type execute` 返回 `accepted / source=Notarized Developer ID`，`--version` 预检返回 `Chromium 159.0.8154.59`。
  - `scripts/record-release-artifact.py`（`logs/20261223-135554-engine369-release-artifact.wmH3In`，exit 0）→ `evidence/engine369-release-artifact.json`：`files=489`、`symlinks=5`、`bytes=600338614`、`executable_sha256=bb4c992d6aa594294befb329ae283d42a7c0272580bfcb0a850e15111b3fd95e`、`spctl_ok=True`。
  - `scripts/package-release-candidate.py`（`logs/20261223-135610-engine369-release-package.PKFmjh`，exit 0）→ 独立公证候选 **`artifacts/engine-159-release-r2`**（保留 `engine-159-release-r1` 未动）：`engine-manifest.json` SHA256 `e4368af29111f0e57b1d1fa4d47febb7e3dfadc65ebb2c075c13a2a1e542878c`，Ed25519 签名通过 `src-tauri/engine-release.pub` 校验，`codesign=ok`、`spctl_ok=True`。
  - `src-tauri/tests/engine_lifecycle_candidate.rs` 更新为严格校验 `engine-159-release-r2`（`require_notarized = true`）。

### 4. 全套回归验证台账（#369，原始退出码）

| 验证项 | 原始退出码 | 证据 / 说明 |
| --- | --- | --- |
| `TABHOUSE_STAGE235_CANDIDATE=.../artifacts/engine-159-release-r2 cargo test --test engine_lifecycle_candidate` | 0 | 5/5 passed（`require_notarized=true`、`notarized=true`、`files=489`、`symlinks=5`、`manifest_sha256=e4368af2...`） |
| `stage368-multi-profile-verify.py --label stage369-release-r2-final`（公证 `engine-159-release-r2`） | 0 | `logs/20261223-135838-engine369-release-r2-stage368-verify.T6YO01` / `evidence/stage369-release-r2-final/summary.json`：`failures=[]`，本地 6 组 + 2 组重启 + 外部 3 档（Turnstile 2/2 PASS、Pixelscan No masking detected、Iphey 100/Trustworthy、BrowserScan 100%、CreepJS 3 个不同 FP ID 且 0 rgba noise）+ 抖音/B站全绿（`open -n -g -j` 后台隐藏零弹窗） |
| 隔离宿主 #369 模式分级端到端验证 `stage369-mode-verify.py` | 0 | `logs/20261223-141116-engine369-mode-verify.64XDZP`：验证 OpenAPI、`/v1/mac-skus` 46 档、Pure 模式原生直通（10 核/16GB/Apple M5）、Multi-Account 指定 `mbp14-m4pro-14c-24g`（14 核/16GB/Apple M4 Pro/1512×982）、模式切换与随机抽签、非法参数 400、测试后隔离宿主 0 Profile |
| `stage367-sku-verify.py --test-root test-runs/engine230-q6AnYm` | 0 | `logs/20261223-141140-engine369-stage367-sku-verify.WvLENZ`（公证 `engine-159-release-r2` + 新宿主全过） |
| `stage235-boundaries.py` | 0 | `logs/20261223-141215-engine369-stage235-boundaries.R43KDc` |
| `engine231-runtime-audit.py --label release369` | 0 | `logs/20261223-141225-engine369-engine231-runtime.qhuK65` |
| `engine231-identity-audit.py --headless` | 0 | `logs/20261223-141319-engine369-engine231-identity.VcibyS` |
| `engine231-noise-runner.py`（首轮 / 复跑 1 / 复跑 2 / 复跑 3） | 2 / 2 / 2 / 2 | `logs/20261223-141334-*`、`141415-*`、`141449-*`、`141517-*`：**零语义失败**，全部仅 1–2 项 0.08–0.96ms 的 `perfRead`/`perfUrl` 微基准波动（在 5% 抖动阈值边沿） |
| `pnpm format && pnpm lint && pnpm check-unused-commands && pnpm build` | 0 | biome / tsrs / clippy `-D warnings` / donut-sync clippy / typos / `test_no_unused_tauri_commands` / Vite 构建全通过 |
| 前端与脚本全部 27 项单元测试（含 `test:i18n-parity`、`test:backend-errors`） | 0 | 27/27 套件全通过 |
| `cargo test --test donut_proxy_integration && cargo test --test vpn_integration` + `donut-sync` | 0 | 25 + 15 + 110 全通过 |
| 隔离 HOME 全量 `cargo test --lib`（去代理环境） | 101 | 2076 passed / 1 failed（既有 TUN 环境 `dialer::tests::a_real_unreachable_first_address_does_not_use_the_whole_limit`）/ 6 ignored |

### 交接边界与发布门控

- 本次未改动生产真实 Profile / seed / Cookie，隔离宿主验证结束后已归零并退出测试实例；
- 本次仅做本地提交，未推送远端、未打 `v*` 标签或触发发布流水线，等待用户验收 UI/交互效果与公证候选后再决定发布时机。

## 阶段经验总结报告：Tabhouse 自维护 Mac 内核现状、与真 Chrome 的客观差异及下阶段实测策略（2026-12-23）

### 1. 当前交付效果与两种模式定位

经过 #230 → #369 完整闭环，Tabhouse 自维护 Mac 内核（`159.0.8154.59`，公证候选 `artifacts/engine-159-release-r2`）在指纹与检测站层面已达成预期目标，并通过配置级伪装模式分级覆盖两类核心业务场景：

- **高风控纯净模式（`pure`）**：面向 Claude、ChatGPT 等强风控单号。不传 GPU、内存、屏幕、字体伪装开关，并锁定本机真实 CPU 核数，向站点呈现 100% 真实本机 Mac 硬件，只做目录/Cookie/代理出口及匹配时区语言的强隔离。
- **同平台多号伪装模式（`multi_account`，默认推荐）**：面向抖音、B站等需要同机多号区分的场景。基于 Apple 官网真实在售的 46 档 M1–M5（Base/Pro/Max）SKU，联动 CPU 核数、统一内存/`deviceMemory`、`Sec-CH-Device-Memory`、WebGL 渲染器与 `MAX_SAMPLES`、WebGPU 特性、Retina 逻辑屏/刘海与 Dock 工作区（`screen` + CSS `matchMedia` 同源）以及 Apple MobileAsset 6 组可选 CJK 字体子集，同时绝不删减 180 族必带系统字体、默认关闭 Canvas/Audio/ClientRects 噪声。实测同机多配置可两两区分、重启 100% 稳定，且外部检测站（Cloudflare Turnstile、Pixelscan、Iphey、BrowserScan、CreepJS）与国内平台（抖音、B站）均无异常。

### 2. 客观边界：与官方 Google Chrome 仍存在的 5 处差异

在常规检测站与已知业务风控下，纯净模式已高度贴近真机 Chrome，多号伪装模式也是当前「可区分」与「零破绽」之间的最优平衡；但从底层技术事实出发，本方案与官方 Google Chrome 仍存在以下客观差异，后续业务排查时需心中有数：

1. **物理硬件渲染底座相同**：为避免触发 Pixelscan `Masking detected` 与 CreepJS `2% rgba noise`，Canvas/Audio/ClientRects 像素噪声默认关闭，因此本机所有配置的真实像素渲染均来自同一块物理芯片（与同芯片同系统的真机 Chrome 撞车、无破绽，但单靠像素本身不区分同机多号）；多号模式下若极端风控通过 GPU 着色器耗时或浮点微特征反推实际物理芯片型号，理论上仍可能发现与声明 SKU 的差异（遇到极严站点直接切纯净模式即可规避）。
2. **不含 Google 闭源组件**：已自带 H.264/AAC（`proprietary_codecs`），音视频播放与创作后台不受影响，但不含 Widevine DRM、Google 账号同步与 Safe Browsing 在线服务，依赖 Widevine 的强版权流媒体（如 Netflix/Spotify 网页端）无法播放。
3. **版本同步周期由自维护节奏决定**：当前固定在 `159.0.8154.59`，无 Google 后台自动热更新；若极少数风控严格比对当天 Google 正式通道精确四段小版本号，需按周期主动跟进升级。
4. **WebRTC 与代理链路特征**：为防真实 IP 泄漏，强制 `--webrtc-ip-handling-policy=disable_non_proxied_udp` 并经本地 `donut-proxy` 出网；表现与挂代理的真 Chrome 一致，但不同于直连网络暴露本地 UDP 候选的真 Chrome。
5. **自动化接入（CDP / MCP）的侧信道边界**：手工打开交互无此问题；通过本地 API/MCP 挂载 CDP 做自动化时，CDP 协议本身与机械化操作节奏仍可能被极严反爬识别，高价值账号仍应优先人工交互或低频模拟。

### 3. 核心结论与下一阶段行动：转向真实业务对照实测

- **技术收敛结论**：浏览器内核与指纹层面的改造在当前架构下已基本做到实用极限——继续堆叠「破坏渲染不变量的假噪声」只会适得其反（制造 Pixelscan/CreepJS 破绽）。平台风控是综合体系，浏览器指纹只是其中一环，IP 纯净度与归属、邮箱/手机号/支付方式、注册与养号行为节奏、内容与账号关联权重同样关键。
- **下一阶段重点（真实环境对照实验）**：
  1. **新 IP 注册可用性验证**：使用一组全新的干净独立 IP，在目标海外/国内平台实际走完注册与登录流程，重点观察是否触发「你的浏览器不支持」、异常验证码循环或直接拒注册等硬拦截。
  2. **对照监测与养号周期观察**：建立对照组（Tabhouse 纯净模式 vs Tabhouse 多号伪装模式 vs 真机官方 Chrome，尽量控制 IP 质量、注册资料与操作节奏一致），持续养号并记录账号存活率、风控弹窗频率与限流/封禁情况，以真实业务长期数据作为最终评判依据。
