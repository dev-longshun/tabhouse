---
name: repo-detach-reset
description: 把克隆或 Fork 来的仓库改成独立仓库：检查许可证、切断与原仓库的连接、重建 git 历史、隔离原工作流和部署入口。用户要抹除原仓库信息、删历史、断开 upstream/origin、清理 README、禁用原工作流时使用。
user-invocable: false
---

# 仓库去关联与历史重置

这些操作都有破坏性：先只读预检，给方案，用户明确授权（「执行」「开始处理」）后再动手。删除一律用 `trash`。

## 1. 预检（只读）

- git 状态：`git rev-parse --is-inside-work-tree`、`git branch --show-current`、`git status --short`
- 远程与 Fork 线索：`git remote -v`
- 许可证与说明文件：`rg --files | rg '^(LICENSE|COPYING|NOTICE|README(\..+)?)$'`
- 工作流与部署入口：`rg --files .github/workflows`、`rg -n 'docker|deploy|release|workflow_dispatch|repository_dispatch' .github/workflows`

## 2. 方案

向用户说明：

- 要做的破坏性动作：删历史、移除 remote、清理 README、处理工作流
- 许可证怎么处理及理由：GPL / AGPL / LGPL / MPL 等有保留义务的许可证，默认保留许可证和版权声明；判断不清先提示风险，等用户确认
- 回滚点：备份放在哪里
- 验收标准：新历史只有初始化提交，remote 只剩新 origin

## 3. 授权后执行

1. 备份：`ts=$(date +%Y%m%d-%H%M%S); cp -R .git ../.git-backup-$ts`；要求高时把整个目录也备份到同级。
2. 断开原仓库：`git remote remove upstream`、`git remote remove origin`（存在才删）。
3. 重建历史：`trash .git` → `git init` → 确认 `.gitignore` → `git add -A` → `git commit -m "chore: initialize independent repository"`。
4. 清理身份信息：按用户要求删除或重写 README，不留原作者 / 原仓库链接；用 `rg -n 'github.com/.+/.+|upstream|fork'` 找残留。
5. 隔离工作流：默认把 `.github/workflows/*.yml|*.yaml` 移到 `.github/workflows.disabled/`。用户要保留的，先改成只用本仓库 secrets、去掉原 owner/repo 的硬编码、重新确认镜像发布目标，再启用。
6. 绑定新仓库：`git remote add origin <新仓库 URL>`（用户提供）。

## 4. 验收并汇报

- `git log --oneline -n 5` 只有新的初始化提交（或用户的新提交）
- `git remote -v` 不含原仓库地址
- `.github/workflows` 里没有会自动触发的旧发布流程，或已改成指向新仓库
- README 和项目元信息不再引用原仓库（许可证要求保留的除外）

汇报内容：预检结论、执行了哪些动作、验收结果、许可证处理结论、新增和修改的文件。

## 回滚

`trash .git` → `cp -R ../.git-backup-<时间戳> ./.git` → 检查 `git log` 和 `git remote -v`。
