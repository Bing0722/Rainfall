# Rainfall

把一个 URL，变成稳定、可断点、可观察的本地文件。

Windows 桌面下载器，使用 Rust + [`gpui-kit`](https://gpui-kit.com) 编写。核心能力：HTTP/HTTPS 单文件下载、分段并发、断点续传、任务队列、限速、自动重试。

## 状态

已完成设计规格评审稿：[`docs/01`](docs/01-技术栈.md) 技术选型、[`docs/02`](docs/02-总体架构.md) 依赖与消息、[`docs/03`](docs/03-领域模型.md) 状态机与持久化、[`docs/04`](docs/04-下载引擎.md) 下载引擎、[`docs/05`](docs/05-界面设计.md) 界面、[`docs/06`](docs/06-工程与交付.md) 验收。已搭建 Cargo 工作区，正在实现第一阶段。可用 `cargo test --workspace` 运行测试。当前入口仅输出版本，尚无可用的桌面下载功能。

## 开工前

1. 读 [`AGENTS.md`](AGENTS.md)——本仓库对编码代理的唯一约定入口（分层、引擎铁律、编码规范、Git 流程）。
2. 读 [`docs/README.md`](docs/README.md)——设计索引与文档同步规则。
3. 安装提交钩子（一次即可）：

   ```powershell
   .\scripts\install-hooks.cmd
   ```

## 提交与版本

**每完成一个工作单元就提交一次**，不要攒到最后。一个工作单元 = 一句话说得清、能单独回退、能单独评审的改动。同一份设计文档的多轮推进，每一轮都是独立提交：

```powershell
# 工作单元：只提交，不打标签
.\scripts\release.cmd -Message "docs(ui): 确定窗口四区结构"

# 发布点：提交并打标签
.\scripts\release.cmd -Message "feat(ui): 完成下载页界面" -Tag
```

`-Bump auto`（默认）固定升级第三位，日常新功能也适用；大更新显式指定 `-Bump minor`，稳定版发布显式指定 `-Bump major`。`!` 不自动提升版本等级。脚本会同步 `VERSION`、`Cargo.toml`、`Cargo.lock`、`CHANGELOG.md`，然后提交；已有暂存内容时拒绝执行，避免混入其他工作单元。**标签默认不打**——版本号追踪每一步，标签只标记值得交付的发布点。详见 `AGENTS.md` §6.1 与 §7。

## 目录

```
AGENTS.md     编码代理约定（分层、引擎铁律、编码规范、Git 流程）
VERSION       版本号唯一来源
CHANGELOG.md  发布记录（脚本自动写入）
docs/         01–06 设计与工程规格
scripts/      release.ps1 / install-hooks.ps1
.githooks/    提交守卫（要求版本号随改动升级）
```

## 构建

工作区尚未创建，`cargo build` 暂不可用。骨架建立后此处会更新为实际命令。
