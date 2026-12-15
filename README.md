# Rainfall

把一个 URL，变成稳定、可断点、可观察的本地文件。

Windows 桌面下载器，使用 Rust + [`gpui-kit`](https://gpui-kit.com) 编写。核心能力：HTTP/HTTPS 单文件下载、分段并发、断点续传、任务队列、限速、自动重试。

## 状态

Windows 桌面版可用，提供普通版和单目录轻量版。完整规格见 [设计文档](docs/README.md)。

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
scripts/      package.cmd / release.cmd / install-hooks.cmd
.githooks/    提交守卫（要求版本号随改动升级）
```

## 构建

在 Windows x64 上使用 Rust stable 和 MSVC 工具链。普通版用 `cargo run` 启动，用 `cargo build --release --locked` 构建。

### 打包轻量版

双击 [scripts/package.cmd](scripts/package.cmd) 即可生成 `dist\Rainfall\Rainfall.exe`。也可以在命令行指定一个输出目录。

```powershell
.\scripts\package.cmd "D:\Apps\Rainfall"
```

把生成的单个 `Rainfall.exe` 放入独立、可写的文件夹即可运行。任务库和设置保存在程序旁，默认下载到其中的 `Downloads`。普通版数据不会自动导入。移动目录后，历史任务和手动指定的路径仍指向原位置。

更新前请先从托盘退出程序，再向原目录打包。打包只替换 `Rainfall.exe`，不会清空目录。分发给其他人时只复制程序，避免附带个人设置、历史记录和下载内容。
