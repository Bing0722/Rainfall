# Rainfall

把一个 URL，变成稳定、可断点、可观察的本地文件。

Windows 桌面下载器，使用 Rust + [`gpui-kit`](https://gpui-kit.com) 编写。核心能力：HTTP/HTTPS 单文件下载、分段并发、断点续传、任务队列、限速、自动重试。

## 状态

早期阶段：仓库目前只有工程约定与发布流程（`AGENTS.md`、`docs/`、`scripts/`）。代码骨架将在下一步建立。

## 开工前

1. 读 [`AGENTS.md`](AGENTS.md)——这是本仓库对编码代理的唯一约定入口。
2. 读 [`docs/README.md`](docs/README.md)——了解权威设计规格在哪里、哪些沿用、哪些替换。
3. 安装提交钩子（一次即可）：

   ```powershell
   .\scripts\install-hooks.cmd
   ```

## 提交与版本

每次改动都要升版本、自动提交并打标签，用同一个入口：

```powershell
.\scripts\release.cmd -Message "fix(engine): 校验短写并回滚进度"
```

`-Bump auto`（默认）按提交类型推断版本：`feat` → minor，带 `!` → major，其余 → patch。脚本会同步 `VERSION`、`Cargo.toml`、`CHANGELOG.md`，然后提交并打 `vX.Y.Z` 标签。详见 `AGENTS.md` 第 7 节。

## 目录

```
AGENTS.md     编码代理约定（分层、引擎铁律、编码规范、Git 流程）
VERSION       版本号唯一来源
CHANGELOG.md  发布记录（脚本自动写入）
docs/         Rust 版的架构与工程文档
scripts/      release.ps1 / install-hooks.ps1
.githooks/    提交守卫（要求版本号随改动升级）
```

## 构建

工作区尚未创建，`cargo build` 暂不可用。骨架建立后此处会更新为实际命令。
