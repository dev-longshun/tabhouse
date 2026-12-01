---
name: web-frontend-baseline
description: Web 前端默认选型与组件复用规范。编写 React Web 前端 UI（页面、组件、交互、样式、状态）时自动应用；用户另行指定风格或项目已有选型时，以用户/项目为准。核心：复用成熟库、每类职责一个库、禁止在已有依赖能表达时自造组件和行为。
user-invocable: false
---

# Web 前端基准 Skill

## 适用范围与优先级

1. 用户本次指定的风格/库 > 项目 `package.json` 已有选型 > 本基准。
2. 本基准只在「新项目」或「该职责尚无选型」时生效；**禁止为套基准替换项目已有的库**。
3. 默认面向 React。Vue / Svelte 等项目按同类职责映射，方案阶段先列出映射等用户确认。

## 三条铁律

1. **复用优先，禁止自造**：已有依赖能正确表达的组件和行为（弹窗、下拉、Tooltip、Tabs、表单校验、拖拽、动画、可调面板等），必须用依赖实现，禁止手写替代品。确实表达不了，在方案里写明原因后再自研。
2. **一类职责一个库**：新增依赖前先查 `package.json` 有无同类库；有就用，没有才在方案里提出新增并说明理由。
3. **统一设计语言**：颜色、圆角、间距、字号只走设计 token（CSS 变量 / Tailwind 主题），禁止在组件里硬编码色值和魔法数；需要新组件先查 shadcn/ui 有无现成的，有就用 CLI 引入再改。

## 默认选型（每类一个）

- UI 组件：shadcn/ui（源码进仓库、可控；风格预设默认 Nova，以 shadcn CLI 当前提供的预设为准）
- 样式：Tailwind CSS（随 shadcn/ui）
- 图标：lucide-react
- 动画：Motion（`motion` 包，从 `motion/react` 导入；不再装 `framer-motion`）
- 可调布局面板：react-resizable-panels
- 拖拽：dnd-kit
- 全局状态：Zustand
- 服务端数据请求/缓存：TanStack Query
- 表单与校验：react-hook-form + zod
- Toast：sonner
- 图表：Recharts（经 shadcn Chart）
- 数据表格：TanStack Table（经 shadcn Data Table）
- 日期：date-fns

## 动效、营销区块与图标：先找成熟开源件，不从零写

- 应用区块（登录、侧边栏、仪表盘、设置页）：先从 shadcn/ui 官方 blocks 拿。
- 落地页动效：依次找 Magic UI（MIT）→ Aceternity UI 免费组件（用前看它的 licence 页）→ React Bits（MIT + Commons Clause：可用于商业产品，不能把组件本身拿去卖）。找到就拷进项目，再把颜色、圆角、字号改成项目 token。
- 动画引擎：默认 Motion；复杂滚动时间线、文字拆分才用 GSAP（2025 起含全部插件免费可商用，禁区只有「做和 Webflow 竞争的无代码动画工具」）；平滑滚动用 Lenis（MIT）；动画插画、加载动画用 LottieFiles 免费素材 + lottie-react。
- 只看不抄：Mobbin（成熟产品的真实截图库，看页面怎么排）、Codrops（学动效思路；demo 代码要用先看单篇授权）。
- 图标：一个项目只用 lucide 一套，缺的用 Tabler Icons（MIT，风格最接近）补；品牌 logo 用 Simple Icons（CC0），第三方登录按钮按该品牌官方规范画。
- 方案里写明每个拷来的组件出自哪里、什么授权；GPL / AGPL 代码不进闭源项目。

## 方案阶段额外说明（并入 protocol-dev 方案输出）

- 用到哪些已有依赖 / shadcn 组件
- 是否新增依赖；若新增，为什么现有依赖不够
- 是否有自研组件；若有，为什么依赖表达不了

## 🚫 严禁行为

- ❌ 同职责重复依赖：framer-motion 与 motion 并存、两个状态库、两套图标库等
- ❌ 手写 Modal / Dropdown / Popover 的定位、焦点管理、ESC 关闭等 shadcn/ui 已处理的行为
- ❌ 已有 lucide-react 仍手写 SVG 图标
- ❌ AI 生成图标、手画 SVG 图标、混用几套风格不同的图标库
- ❌ 成熟开源件里已有的动效（数字滚动、跑马灯、光束、视差、文字动画）自己从零写
- ❌ 组件里写死 `#3b82f6`、`padding: 13px` 之类，不走 token
