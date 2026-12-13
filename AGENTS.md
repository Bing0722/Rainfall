# Rainfall（Rust 版）· Agent 约定

本文件是 Codex / 任意编码代理在本仓库工作的**唯一入口约定**。开工前整篇读完；与任务无关的章节可跳过，但「§4 领域与引擎的不可谈判规则」与「§7 Git 与版本」两节不得跳过。

**最短行动路径**：读 §1 找规格 → 读 §3 确认该改哪个 crate → 读 §4 检查有没有踩铁律 → 改 → 跑 §6 的验证命令 → 用 §7.2 的 `release.cmd` 提交。

---

## 1. 项目是什么

Rainfall 是一个 Windows 桌面下载器：把一个 URL 变成稳定、可断点、可观察的本地文件。核心能力是 HTTP/HTTPS 单文件下载——分段并发、断点续传、队列、限速、自动重试。

本仓库是**同一产品的 Rust 重写**，技术栈为 `gpui-kit`（GPUI + GPUI Base + GPUI Component）。

> **当前状态（2026-12-13）**：仓库刚初始化，只有约定与工程骨架（`AGENTS.md`、`docs/`、`scripts/`）。`Cargo.toml`、`crates/`、`src/` 尚未创建；§3 的目录是实现目标，不是现状。第一次动代码时先搭工作区骨架，再按本文件分层。

| 事项 | 值 |
| --- | --- |
| 仓库根 | `D:\Project\Rust\Rainfall` |
| 产品名（用户可见） | `Rainfall` |
| 包名 / crate 前缀 | `rainfall`（`rainfall_core`、`rainfall_engine` …） |
| 可执行文件 | `rainfall.exe`（`Rainfall.exe` 由打包步骤改名） |
| 目标平台 | Windows 10/11 x64（首要）；其他平台不保证 |
| 数据目录 | `%APPDATA%\Rainfall`（`settings.json`、`tasks.db`、`logs\`） |

### 设计规格在哪里读

产品、架构、领域模型、下载引擎、界面设计的**权威规格**在旧 C++ 原型目录：

```
D:\Project\Rainfall\docs\
  01-技术栈.md   02-总体架构.md   03-领域模型.md
  04-下载引擎.md 05-界面设计.md   06-工程与交付.md   07-文档同步规则.md
D:\Project\Rainfall\design\      （图纸、界面稿、设计令牌）
```

- 该目录是**只读参考**：不修改、不提交、不在其中执行任何写操作。
- 规格里的 Qt/C++ 实现细节（`QNetworkAccessManager`、`QFile`、`QSqlDatabase`、QSS）属于**旧栈决策**，不照搬；只沿用其中的产品行为、状态机、写盘铁律、错误分类、文案与界面结构。
- 移植到 Rust 时的取舍写进本仓库 `docs/`，不要散落在代码注释里。

---

## 2. 技术栈与依赖纪律

```toml
[dependencies]
gpui-kit = "0.13"
```

| 层 | 用法 |
| --- | --- |
| 全部 | `use gpui_kit::*;`（GPUI 本体）；`edition = "2024"` |
| 组件 | `gpui_kit::component::{button, input, table, dialog, notification, ...}` |
| 无样式行为层 | `gpui_kit::base` |
| 默认图标 | `gpui_kit::assets::Assets` |

**硬性规则**

1. **只有 `gpui-kit` 一个 GUI 依赖。** GPUI、`gpui-base`、`gpui-component` 都通过它引入，**不要**在 `Cargo.toml` 里单独列 `gpui`、`gpui-component`。
2. **不得臆造 API。** 改 UI 前必须查当前版本的签名（`~\.cargo\registry\src\*\gpui-kit-0.13.0\src\` 或 `https://gpui-kit.com/component/{name}.md`），不要用 React / CSS / 旧版 GPUI 的例子类比出"看起来对"的方法。
3. **UI 工作前必须先读 skill**（Codex 已装）：
   - `~\.codex\skills\gpui-kit\SKILL.md` 及其 `references/coding-guides.md`
   - `~\.codex\skills\gpui-kit-design-guides\SKILL.md` 及其 `references/design-guides.md`（有任何可见界面的改动都要读）
4. 新增第三方依赖需要理由：写进 `docs/`（用途、体积、许可证、升级责任），并优先考虑用标准库或 `gpui-kit` 已有能力实现。
5. 异步 I/O 用 `cx.spawn` / `background_spawn` + `Task`；下载引擎的网络栈不依赖 GPUI，必须能脱离 UI 单测。

---

## 3. 目录与分层

```
Rainfall/
├─ Cargo.toml              工作区根（workspace）
├─ VERSION                 版本号唯一来源（见 §7）
├─ CHANGELOG.md            发布记录（由脚本写入）
├─ AGENTS.md               本文件
├─ docs/                   Rust 版的架构 / 领域 / 引擎 / 界面 / 工程文档
├─ crates/
│  ├─ core/                rainfall_core      值类型、错误码、路径与命名、格式化、日志
│  ├─ domain/              rainfall_domain    任务、分段、状态机、快照 DTO
│  ├─ engine/              rainfall_engine    探测、分段规划、传输循环、限速、重试、写盘
│  ├─ storage/             rainfall_storage   SQLite 仓储与迁移
│  ├─ app/                 rainfall_app       控制器、设置、托盘、通知、单实例
│  └─ ui/                  rainfall_ui        GPUI 视图、委托、对话框、主题
├─ src/main.rs             组装依赖、启动窗口
├─ tests/                  集成测试与 MockHttpServer
└─ scripts/                release.ps1 等工程脚本
```

**依赖方向严格单向**：`ui → app → engine → domain → core`，`storage → domain`。

- `engine` 不引用 `ui`、`app`；它通过 trait（如 `TaskStore`）声明持久化需求，由 `app` 注入实现。
- `domain` 是纯数据与规则，不碰 IO、不碰 `gpui`。
- `ui` 不直接读写文件、不直接发网络请求。
- 违反上述方向的 `use`，在 review 时一律打回。

---

## 4. 领域与引擎的不可谈判规则

这些规则决定了"暂停后能不能续、崩溃后文件坏不坏"，任何改动都不得违反。

1. **状态迁移集中在一处**：`TaskStateMachine::can_transition(from, to)`。Worker 与 Controller 只能经它改状态；非法迁移 debug 断言、release 记日志并忽略。
2. **先写盘成功，再推进 `committed` 偏移。** 顺序反了，崩溃后会跳过从未落盘的区间，文件中出现一段全 0。
3. **续传必须带 `If-Range`**（ETag 或 Last-Modified）。否则服务端换文件后新旧内容被拼进同一文件且无任何报错。
4. **`committed_offset` 是绝对文件偏移**（已落盘的最后字节 +1），不是段内相对量。
5. **字节一律 `i64`/`u64`**，禁止 `i32`/`f32` 存字节数、偏移量与速度。
6. **写入必须检查返回值**。短写即文件已损坏，归 `DiskWrite` 错误，不得继续推进进度。
7. **磁盘写入不 `fsync` 每块**；靠 2 s 一次的进度提交与 `committed` 语义保证崩溃后最多重下 2 s 数据。
8. **限速 0 表示不限**，不是暂停；暂停只能由状态机表达。
9. **错误分三层**：传输层（socket/TLS/HTTP）→ 引擎层（归一化为 `DownloadError` + 是否可重试）→ 呈现层（一句人话 + 一个建议动作）。呈现层文案不得泄漏技术细节，细节进详情页。
10. **服务器不提供 ETag/Last-Modified 且文件被中途替换**是协议层无法消除的风险：文档明说，不假装解决，也不因此加隐藏行为。

边界场景（不支持 Range、无 `Content-Length`、磁盘写满、文件被外部删除/改名、网络切换、休眠唤醒、0 字节文件、>50 GB、1000+ 任务）每条都要有对应测试，清单见旧项目 `04-下载引擎.md` §9。

---

## 5. 编码规范

| 项 | 约定 |
| --- | --- |
| 格式化 | `cargo fmt`（rustfmt 默认）；不得手工对齐 |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` 必须干净 |
| 命名 | 类型/枚举 `PascalCase`，函数/方法 `snake_case`，常量 `SCREAMING_SNAKE_CASE`；枚举变体表达语义而非缩写 |
| 错误 | 库 crate 用 `thiserror` 定义具体错误枚举；只有可重试性判断需要 `is_retryable()`；**禁止**在引擎内部 `unwrap()`/`expect()` 处理可预期的 IO 与网络失败 |
| 日志 | `tracing`（或 `log` + 统一订阅），分类为 `app.ui` / `app.engine.sched` / `app.engine.net` / `app.storage` / `app.probe`；release 默认 `warn` 以上 + 滚动文件 |
| 时间 | 内部统一 UTC 毫秒（`i64`），展示层转本地时区 |
| 字符串 | 用户可见文案集中管理，便于后续 i18n；代码里不出现散落的中文字面量（注释可以） |
| 并发 | 网络与磁盘 IO 用异步任务；CPU 密集（哈希、跨盘搬运）走 `background_spawn`；不 `block_on` 在 UI 线程 |
| unsafe | 默认禁止；确需时单独文件 + `// SAFETY:` 说明 + 单测 |
| 注释 | 写"为什么"不写"是什么"；跨线程/跨层契约必须在类型或 trait 上写明不变量 |

**UI 规范**（详见 design guides，此处只列最容易被违反的）：

- 颜色、间距、圆角、字号一律用 `cx.theme()` 语义令牌，**禁止裸十六进制色值**。
- 应用内命令用 `Button`（`ghost` / `outline` 表示次要），`Link` 只用于外部 URL。
- 重复元素用**领域 ID** 作 `ElementId`，不用列表下标。
- 悬停、聚焦、选中、禁用、加载、校验失败、危险操作，状态必须可见且一致。
- 覆盖层（Dialog/Sheet/Notification）Esc 关闭并归还焦点；破坏性操作使用 `AlertDialog`，标题点名对象、按钮点名结果（`删除「xxx」？` + `删除`）。
- 大量数据用虚拟化组件（`DataTable` / `VirtualList` / `List`），不做全量渲染。

---

## 6. 代码改动的工作流

1. **先读再改**：最近的实现、它的测试、相关组件文档；不靠记忆写 API。
2. **规格先行**：行为变化先改 `docs/`，再改代码（旧项目 `07-文档同步规则.md` 的流程）。文档与实现不一致时，代码要向文档收敛，或者明确改文档。
3. **小步提交**：一个提交只做一件可描述的事；不做无关重构、不改无关格式。
4. **自测**：`cargo fmt --check` → `cargo clippy ... -D warnings` → `cargo test`。涉及 UI 的改动还要实际跑起来看一眼（Windows 下 `gpui-kit` 的 driver 截图不可用，必须人工/录屏确认）。

**验证命令**

```powershell
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo run
```

> 未运行的检查不得写成"通过"。做不到就说做不到，并说明原因。

---

## 7. Git 与版本（每次改动都要执行）

这是本项目的硬性流程：**任何一次改动（小优化或大版本升级）都必须先确定版本号、再自动提交，提交内容与当前改动对应。**

### 7.1 版本号规则

版本号唯一来源是仓库根的 `VERSION` 文件（`x.y.z`），与 `Cargo.toml` 中的 `version` 保持一致（脚本会同步写入）。标签形如 `v0.1.0`。

工作区**必须**让各 crate 继承同一版本，否则脚本只能同步根 manifest：

```toml
# Cargo.toml（根）
[workspace.package]
version = "0.1.0"     # 由 release.ps1 自动改写

# crates/core/Cargo.toml
[package]
version.workspace = true    # 各 crate 一律这样写，不要各自硬编码版本
```

`release.ps1` 会改写 `[package]` 或 `[workspace.package]` 段下的 `version`；若发现某个 crate 里写死了版本号，视为配置错误，需先改成 `version.workspace = true`。

| 改动性质 | 版本动作 | 例子 |
| --- | --- | --- |
| 小优化、修 bug、文案/样式微调、重构不改行为、文档 | `patch` | 0.1.0 → 0.1.1 |
| 新功能、新组件、新能力（向后兼容） | `minor` | 0.1.1 → 0.2.0 |
| 破坏性变更（数据库 schema 不兼容、配置格式变更、公共接口移除） | `major` | 0.2.0 → 1.0.0 |

- 0.x 阶段：`minor` 用于功能性里程碑，`major` 留给 V1.0 的正式发布与真正的破坏性变更。
- 预发布用 `-alpha.1` / `-beta.2` 后缀（`VERSION` 支持，脚本只在需要时使用）。
- 一个提交只升一次版本号；不要把多个不相关目的塞进同一次发布。

### 7.2 一键发布（推荐给代理使用，非交互）

```powershell
# 小优化 / 修复
.\scripts\release.cmd -Bump patch -Message "fix(engine): 修正段写入后进度未校验短写"

# 新功能
.\scripts\release.cmd -Bump minor -Message "feat(engine): 支持 6 段并发与段级续传"

# 破坏性变更
.\scripts\release.cmd -Bump major -Message "feat(storage)!: 任务库 schema 改为 v2"

# 只看计划，不落盘
.\scripts\release.cmd -Bump patch -Message "docs: ..." -DryRun
```

脚本行为：读取 `VERSION` → 计算新版本 → 同步 `Cargo.toml` → 在 `CHANGELOG.md` 顶部插入本次条目（含变更文件清单）→ 暂存 → 用给定标题 + 自动正文提交 → 打 `vX.Y.Z` 注释标签。

- 标题**必须**是 Conventional Commits 形式：`<type>(<scope>): <中文说明>`，type ∈ feat/fix/docs/refactor/perf/test/build/ci/style/chore/revert。标题写清动作与结果，不写"更新代码"。
- `-Bump` 省略时为 `auto`：提交标题带 `!` → major，`feat` → minor，其余 → patch。标题与版本因此永远一致。
- 正文由脚本按暂存内容生成（新增/修改/删除的文件），不需要手工维护。
- 默认只做本地提交与标签，**不推送**；需要推送时加 `-Push`（远程必须已配置）。
- 参数：`-Path <路径>` 只提交指定路径（`VERSION` 与 `Cargo.toml` 始终随本次发布一起提交）；`-NoTag` 不打标签；`-SkipChecks` 跳过 `cargo fmt --check`；`-AllowEmpty` 允许空提交；`-DryRun` 只打印计划。

### 7.3 提交守卫

仓库自带 `pre-commit` 钩子（`.githooks/pre-commit`），会在**提交内容包含代码改动但 `VERSION` 未变化**时直接拒绝，避免"忘了升版本"。克隆或首次使用后执行一次：

```powershell
.\scripts\install-hooks.cmd
```

- 钩子只改 `VERSION`/`CHANGELOG.md` 的提交会放行（版本记录本身）。
- 紧急情况下可用 `SKIP_VERSION_CHECK=1 git commit ...` 绕过，但必须在下一次提交前补齐版本号与 CHANGELOG，并说明原因。
- 钩子是兜底，不是替代：正常流程始终走 `release.cmd`。

### 7.4 手工提交时同样有效

若因故没有用脚本提交（例如只改文档、或脚本无法运行），仍必须：

1. 手工更新 `VERSION` 与 `CHANGELOG.md`，保持与 `Cargo.toml` 一致；
2. 用 Conventional Commits 写提交信息；
3. 提交后执行 `git tag -a vX.Y.Z -m "vX.Y.Z"`。

缺少版本号或标签的提交视为未完成，需要在下一个提交里补齐并在说明中写清。

### 7.5 禁止事项

- 不 `git push --force`；不改写已推送的历史（`amend`/`rebase`/`reset` 仅限未推送的本地提交）。
- 不提交 `target/`、日志、数据库文件、本地配置、密钥与任何凭据（`.gitignore` 已覆盖，仍要检查 `git status`）。
- 不删除他人改动、不擅自 `stash` 用户的工作区。
- 不 `--no-verify` 跳过钩子来"让它过去"；钩子报错先修问题。

---

## 8. 文档同步

- `docs/` 与代码同一次提交更新；改了行为却不改文档，视为未完成。
- 文档只写**设计与意图**，不贴大段实现代码；代码向文档收敛。
- 单一来源：版本号在 `VERSION`，依赖版本在 `Cargo.toml`，状态机以代码中的 `can_transition` 与 `docs/` 表格一致。
- 新增 crate、新增依赖、改变分层方向 → 必须更新 `docs/` 与本文件（`AGENTS.md`）的相关章节。

---

## 9. 完成前自检

- [ ] 行为符合 `docs/` 规格，边界场景有测试
- [ ] 依赖方向未被破坏，`engine`/`domain` 未引入 `gpui`
- [ ] 字节、偏移、时间类型正确（`i64`/UTC 毫秒）
- [ ] `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test` 全部通过（或有明确的未运行理由）
- [ ] 用户可见文案集中管理，无裸色值、无裸魔法数字
- [ ] `VERSION`、`Cargo.toml`、`CHANGELOG.md`、git 标签四者一致
- [ ] 提交信息符合 Conventional Commits，且只包含本次改动
