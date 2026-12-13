# Rainfall · Agent 约定

本文件是 Codex / 任意编码代理在本仓库工作的**唯一入口约定**。开工前整篇读完；与任务无关的章节可跳过，但「§4 领域与引擎的不可谈判规则」与「§7 Git 与版本」两节不得跳过。

**最短行动路径**：读 §1 找规格 → 读 §3 确认该改哪个 crate → 读 §4 检查有没有踩铁律 → 改 → 跑 §6 的验证命令 → 用 §7.2 的 `release.cmd` 提交。

---

## 1. 项目是什么

Rainfall 是一个 Windows 桌面下载器：把一个 URL 变成稳定、可断点、可观察的本地文件。核心能力是 HTTP/HTTPS 单文件下载——分段并发、断点续传、队列、限速、自动重试。

本仓库是**独立的新项目**，不继承任何外部代码库或既有实现。所有设计规格都在本仓库 `docs/` 内，自洽、可评审、可修改；仓库之外没有需要参照的权威来源。

> **当前状态（2026-12-13）**：处于设计评审阶段，已有约定、设计规格（`docs/01`–`06`）与发布流程。`Cargo.toml`、`crates/`、`src/` 尚未创建；§3 的目录是实现目标，不是现状。第一次动代码时先搭工作区骨架，再按本文件分层。

| 事项 | 值 |
| --- | --- |
| 仓库根 | `D:\Project\Rust\Rainfall` |
| 产品名（用户可见） | `Rainfall` |
| 包名 / crate 前缀 | `rainfall`（`rainfall_core`、`rainfall_engine` …） |
| 可执行文件 | `rainfall.exe`（`Rainfall.exe` 由打包步骤改名） |
| 目标平台 | Windows 10/11 x64（首要）；其他平台不保证 |
| 数据目录 | `%APPDATA%\Rainfall`（`settings.json`、`tasks.db`、`logs\`） |

### 设计规格在哪里读

规格即本仓库 `docs/`，按问题查，不按顺序背：

| 文件 | 回答什么 |
| --- | --- |
| [`docs/01-技术栈.md`](docs/01-技术栈.md) | 为什么是这套工具链、HTTP、TLS、数据库与 UI 组合；候选依赖的体积、许可证与升级责任 |
| [`docs/02-总体架构.md`](docs/02-总体架构.md) | 谁持有状态、谁能改状态、暂停何时能向用户确认 |
| [`docs/03-领域模型.md`](docs/03-领域模型.md) | 哪些迁移合法、崩溃后哪些数据可信、Windows 命名规则 |
| [`docs/04-下载引擎.md`](docs/04-下载引擎.md) | 何时拆段、续传、重下或停止；限速与重试的数值 |
| [`docs/05-界面设计.md`](docs/05-界面设计.md) | 用户如何判断进度、定位问题、恢复；命令可用性矩阵 |
| [`docs/06-工程与交付.md`](docs/06-工程与交付.md) | 用什么证据证明文件正确、界面流畅；分阶段退出条件 |

- 规格与代码冲突时，**代码向文档收敛**，或者先改文档再改代码；不允许让两者长期不一致。
- 文档只写契约与意图，不写算法细节的实现；写不进去的取舍进对应章节的"依据"栏，不要散落在代码注释里。

---

## 2. 技术栈与依赖纪律

| 边界 | 选定 | 依据与复审条件 |
| --- | --- | --- |
| 工具链 | Rust stable、Edition 2024、MSVC x64、Cargo workspace | 共用 `workspace.package` 与依赖表；应用提交 `Cargo.lock` |
| 桌面 | `gpui-kit` 0.13 | 唯一 GUI 入口；表格复用选择、焦点与虚拟化，只定制进度单元格 |
| 网络 | Tokio 多线程运行时 + `reqwest` 异步客户端，Windows 优先 native-tls | 关闭自动解压、隐式重试与自动跳转；TLS 与代理以锁定版本复核 |
| 磁盘 | 标准库文件 + 有界阻塞工作队列 | 每任务一个逻辑写入者，串行定位与写入 |
| 任务库 | `rusqlite` + bundled SQLite，单线程持有连接 | 段与任务状态必须同一事务；不引入 ORM 或第二套连接池 |
| 配置 / 诊断 | `serde` / `serde_json`、`thiserror`、`tracing` | 低频设置与高频检查点分离；库保留类型化错误 |
| 完整性 | `sha2` | 仅在有可信整文件摘要时流式核验 |

完整候选账本（体积来源、许可证、升级责任）见 [`docs/01-技术栈.md`](docs/01-技术栈.md)；新增或替换依赖必须同步那张表。

**硬性规则**

1. **只有 `gpui-kit` 一个 GUI 依赖。** GPUI 本体、`gpui-base`、`gpui-component` 都通过它引入，**不要**在 `Cargo.toml` 里单独列 `gpui`、`gpui-component`。
2. **不得臆造 API。** 改 UI 前必须查当前锁定版本的签名（`~\.cargo\registry\src\*\gpui-kit-0.13.0\src\` 或 `https://gpui-kit.com/component/{name}.md`）；不要从 React / CSS / 其他 GUI 框架的例子类比出"看起来对"的方法。
3. **UI 工作前必须先读 skill**（Codex 已装）：
   - `~\.codex\skills\gpui-kit\SKILL.md` 及其 `references/coding-guides.md`
   - `~\.codex\skills\gpui-kit-design-guides\SKILL.md` 及其 `references/design-guides.md`（有任何可见界面的改动都要读）
4. **引擎不依赖 GUI。** `engine`、`domain`、`core`、`storage` 必须在无窗口环境下可测试；断网、短写、崩溃恢复都在无 GPUI 的测试里复现。
5. 异步 I/O 用 `cx.spawn` / `background_spawn` + `Task`；网络与写盘在独立 Tokio 运行时上，GPUI 主线程不等待 IO。

---

## 3. 目录与分层

```
Rainfall/
├─ Cargo.toml              工作区根（workspace.package 统一版本与依赖）
├─ Cargo.lock              应用级锁定，入库
├─ VERSION                 版本号唯一来源（见 §7）
├─ CHANGELOG.md            发布记录（由脚本写入）
├─ AGENTS.md               本文件
├─ docs/                   01–06 设计与工程规格
├─ crates/
│  ├─ core/                rainfall_core      值类型、路径与命名、格式化、错误码
│  ├─ domain/              rainfall_domain    任务、分段、状态机、快照
│  ├─ engine/              rainfall_engine    调度、探测、传输、写入顺序、限速、重试、TaskStore
│  ├─ storage/             rainfall_storage   SQLite 连接、迁移、批量事务
│  ├─ app/                 rainfall_app       控制器、运行时生命周期、设置、托盘、通知、单实例
│  └─ ui/                  rainfall_ui        GPUI 视图、表格委托、对话框、主题
├─ src/main.rs             装配：定义仓储适配、注入依赖、启动窗口
├─ tests/                  集成测试与脚本化 HTTP 服务、故障注入
└─ scripts/                release.ps1 / install-hooks.ps1
```

**依赖方向严格单向**（沿箭头，不得反向）：

```
main → ui → app → engine → domain → core
main → storage → domain
```

| 所有者 | 持有 | 不允许 |
| --- | --- | --- |
| `ui` | 窗口、表格委托、选中 ID、输入草稿 | 文件、HTTP、数据库、直接改任务状态 |
| `app` | 控制器、运行时生命周期、设置、托盘、通知、单实例 | 根据界面显示值推算可续传位置 |
| `engine` | 调度器、探测与传输、写入顺序、重试、`TaskStore` 接口 | 引用 GPUI 或具体数据库 |
| `storage` | SQLite 连接、迁移、批量事务 | 反向依赖引擎 |
| `domain` / `core` | 纯状态与快照 / 值类型、路径规则、格式与错误 | 在领域计算中访问系统资源 |

- **仓储适配**由 `main` 定义本地包装类型：包装 `storage` 的仓储并实现 `engine` 的 `TaskStore`，交给 `app` 注入。这样满足 Rust 孤儿规则，`storage` 只需理解 `domain` 的记录。
- `app` 向 `ui` 提供命令与只读视图类型；`ui` 不反向调用引擎。
- 违反上述方向的 `use`，在 review 时一律打回。

### 3.1 运行时的消息契约

完整时序见 [`docs/02`](docs/02-总体架构.md)，这里只记必须遵守的约束：

- GPUI 主线程分发命令，经**有界通道**交给独立 Tokio 运行时。队满要明确提示"未受理"；暂停与退出走预留控制通道。主线程不等待 IO。
- **调度器是任务状态的唯一写入者。** 新建先提交任务再回执；按高／普通／低排序，同级按创建时间与 ID 排队，不抢占；默认同时 3 个任务（可调 1–10）；退避期间释放槽位。
- 网络任务按段读取，每个活动任务初始最多排队 8 块、每块至多 256 KiB；队列满就停止拉取。默认三任务的排队载荷上限约 6 MiB，另计 HTTP 缓冲与正在写入的块。
- 写入者只回报**绝对偏移**。调度器每 100 ms 合并发生变化的行，经 `app` 送出快照；`ui` 用 `cx.spawn` 等通知，**仅在主线程更新实体**。
- **进度允许合并；命令回执、失败、删除与终态必须可靠送达。** 窗口重建先取完整快照，再接收增量。
- 工作任务只报告事实，不判断该不该继续；停止期间继续接收本代写回，排空后才切代。

---

## 4. 领域与引擎的不可谈判规则

这些规则决定了"暂停后能不能续、崩溃后文件坏不坏"。任何改动都不得违反；调整其中任何一条都要先改 `docs/03`／`docs/04` 并说明代价。

### 4.1 状态与数据

1. **`TaskStateMachine::can_transition(from, to)` 是唯一入口。** 调度器是任务状态的唯一写入者；界面与工作任务都不直接改状态。非法迁移在 debug 断言、release 记警告并忽略；重复命令由调度器幂等处理。完整迁移表见 [`docs/03`](docs/03-领域模型.md) §2。
2. **段是半开区间 `[start, end)`**，恒满足 `start ≤ committed_offset ≤ end`；`committed_offset` 是成功写入的最后一个字节之后的**绝对文件偏移**，不是段内相对量。已下载量 = 各段 `committed_offset − start` 之和。
3. **已知长度的非空文件，各段首尾相接、完整覆盖 `[0, N)`**；未知长度只有一个段且 `end` 为空，正常结束才确定长度；空文件零段。百分比计算避免先用 `i64` 乘 100。
4. **字节、偏移、速度一律非负 `i64`**，未知长度用 `None`，零表示已知为空；**禁止** `i32`／`f32` 承载。时间戳为 UTC 毫秒 `i64`，计算间隔用单调时钟。
5. **消息带任务 ID、执行代次与递增序号。** 旧代次与旧序号一律无效；删除任务时保留失效标记，直到旧生产者退出。代次是防"旧写入者污染新文件"的唯一手段。

### 4.2 写入与续传

6. **先写入成功，再推进内存偏移。** 网络收包、入队、文件长度、预分配长度都不计入进度。顺序反了，崩溃后会跳过从未落盘的区间，文件里出现一段全 0。
7. **单次短写立即判 `DiskWrite`**，空间不足单独归类；失败的那一块不推进进度，保留上一次有效检查点。
8. **不逐块 `fsync`。** 每 2 秒批量提交变化的段，状态边界立即提交；正常调度下崩溃最多重下约 2 秒数据。数据库阻塞与突然断电超出这个预算，文档已声明。
9. **续传必须带 `If-Range`，且首选强 ETag**；只有没有 ETag 且 `Last-Modified` 可作强验证器时才用日期；**弱 ETag 不可用**。没有合格验证器时显示"不可续传"、走单流，继续前告知用户需从头下载。
10. **续传响应先裁决再写入**：`206` 需核对起止、总长、编码与返回的验证器，越界数据拒写；`200` 表示服务器忽略范围或资源已变，停止整代、排空写入、提示重新下载，**严禁把全量数据追加到旧偏移**；`416` 只表示范围无法满足，**绝不单独判完成**，必须重新探测并复核本地记录。
11. **恢复前必须复核文件身份**：文件丢失、缩短或被替换都不得沿用旧偏移；外部替换的文件禁止覆盖，保留可疑文件并提示另建。重建文件前必须确认旧写入者已退出——过滤过期消息无法阻止旧句柄写盘。
12. **暂停是一次有确认的操作**：停止接收新块 → 排空已接收块 → 原子提交段记录与 `Paused` → **事务成功才回复"已暂停"**；事务失败保留旧检查点并明确告知。

### 4.3 网络、限速与失败

13. **只接收 HTTP(S)**；探测与传输统一请求 `identity` 编码。HEAD 预算 3 秒、至多 3 次重定向、跨源不转发认证信息；HEAD 不可用或信息不全时继续 GET 探测。真实范围响应优先于 `Accept-Ranges` 声明。
14. **拆分条件**：`N > 0` 且可安全分段时，段数取 `ceil(N / 8 MiB)` 与用户上限的较小值（默认 4，硬上限 6）；小于 2 MiB、无范围支持或未知长度走单流。六段是产品资源上限，调度器计数的是并发请求数。
15. **限速 0 表示不限**，不是暂停。全局与任务两级令牌桶同时授权，每 100 ms 按单调时钟实际间隔补充，容量约四分之一秒速率；等待配额或写队列期间**不计网络空闲**。
16. **重试有预算**：DNS／连接中断／超时／暂时性 5xx 默认最多 5 次，首次 1 秒、逐次翻倍、±20% 抖动、上限 30 秒；`429` 尊重 `Retry-After` 并把该主机并发降为 1；同段连续失败 3 次终止；60 秒内累计失败 8 次熔断。`401/403/404/410/407`、证书失败、磁盘错误都不自动重试。
17. **错误分三层**：传输层（socket／TLS／HTTP）→ 引擎层（归一化为 `DownloadError` + 可重试性）→ 呈现层（一句人话 + 一个建议动作）。呈现层不泄漏技术细节，脱敏后的细节进详情页。

边界场景清单与逐条验收见 [`docs/06`](docs/06-工程与交付.md) §1 的 01–18 号用例，**每条都要有对应测试**。调整任何规则都要同步那张表。

### 4.4 持久化与启动恢复

18. **数据目录 `%APPDATA%\Rainfall`**：`settings.json` 存版本化偏好（同目录临时写完再替换），`tasks.db` 存恢复事实，`logs\` 存脱敏事件；代理凭据交给 Windows 凭据存储，**不写进任何文件**。
19. **SQLite 固定 PRAGMA**：`journal_mode=WAL`、`synchronous=NORMAL`、`foreign_keys=ON`、`busy_timeout=3000`。段与任务状态**同一事务**、串行执行、**拒绝旧代次覆盖**；写入失败保留上次事务并提示。
20. **启动先读 `user_version`**：新于程序支持版本则**停止写入**；升级前备份一致快照，按编号在同一事务内迁移并更新版本；失败回滚并保留原库，提示恢复或重试——**不要**把迁移失败误判为数据库损坏。
21. **恢复时不沿用可疑偏移**：检查文件身份、预期长度、段覆盖与远端验证器；中断的 `Probing`／`Downloading` 经 `Pausing` 收敛到 `Paused`，中断校验保留 `Verifying` 并重新校验全文件。只有所有写入者退出且最后事务成功才清除 `dirty`。
22. **Windows 命名按 [`docs/03`](docs/03-领域模型.md) §5 执行**：仅取叶名，替换非法字符与控制字符，清理首尾空格与尾点，避开设备名（`CON.txt` → `_CON.txt`），保留扩展名按 180 个 UTF-16 码元截断且不拆代理对。用独占新建原子占位，冲突依次编号。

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

**UI 规范**（完整规则见 [`docs/05`](docs/05-界面设计.md) 与 design guides，此处只列最容易被违反的）：

- 颜色、间距、圆角、字号一律用 `cx.theme()` 语义令牌，**禁止裸十六进制色值**。44 / 56 行高、6 / 10 进度条高是设计参考值，统一映射到主题与密度配置。
- 应用内命令用 `Button`（`ghost` / `outline` 表示次要），`Link` 只用于外部 URL。
- 重复元素用**领域 ID** 作 `ElementId`，不用列表下标；排序、搜索、虚拟行复用后仍按 ID 定位选择与焦点，只刷新受影响的行，传输刷新不抢焦点。
- 悬停、聚焦、选中、禁用、加载、校验失败、危险操作，状态必须可见且一致。状态不能只靠颜色区分，必须配图标或文字。
- 覆盖层（Dialog/Sheet/Notification）Esc 关闭并归还焦点；破坏性操作使用 `AlertDialog`，标题点名对象、按钮点名结果（`删除「报告.pdf」？` + `删除`）。
- 大量数据用虚拟化组件（`DataTable` / `VirtualList` / `List`），不做全量渲染。
- **分段进度条按实际字节区间映射**，段内只填已写部分；总百分比按字节加权，**不能平均各段百分比**。未知长度显示不确定态 + 已累计字节；已知 0 字节在完成后显示 100%。
- **命令可用性集中判断**：键盘、工具栏、右键菜单共用同一套状态判定（矩阵见 `docs/05` §2）。选中项被过滤后不对隐藏行执行批量命令。

---

## 6. 代码改动的工作流

1. **先读再改**：最近的实现、它的测试、相关组件文档；不靠记忆写 API。
2. **规格先行**：行为变化先改 `docs/` 对应章节，再改代码。文档与实现不一致时，代码向文档收敛；确需偏离就在文档里写明偏离理由。
3. **小步提交**：一个提交只做一件可描述的事；不做无关重构、不改无关格式。
4. **自测**：跑完下面四条命令。涉及 UI 的改动还要实际跑起来看一眼（Windows 下 `gpui-kit` 的 driver 截图不可用，必须人工或录屏确认）。引擎与恢复相关的改动必须在**无 GPUI** 的测试里复现过。

**验证命令**

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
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
- 文档只写**契约与意图**，不贴大段实现代码；代码向文档收敛。
- 单一来源：版本号在 `VERSION`，依赖版本在 `Cargo.toml`，状态机以代码中的 `can_transition` 与 `docs/03` §2 表格一致，边界用例以 `docs/06` §1 表格为准。
- 新增 crate、新增依赖、改变分层方向 → 必须同时更新 `docs/01`／`docs/02` 与本文件的 §2／§3。

---

## 9. 完成前自检

- [ ] 行为符合 `docs/` 规格，`docs/06` §1 的相关边界用例有对应测试
- [ ] 依赖方向未被破坏，`engine`／`domain`／`core`／`storage` 未引入 `gpui`
- [ ] 字节、偏移、速度用非负 `i64`，时间是 UTC 毫秒 `i64`
- [ ] 状态只经 `can_transition` 修改，消息带 ID／代次／序号
- [ ] `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace` 全部通过（或有明确的未运行理由）
- [ ] 用户可见文案集中管理，无裸色值、无裸魔法数字
- [ ] `VERSION`、`Cargo.toml`、`CHANGELOG.md`、git 标签四者一致
- [ ] 提交信息符合 Conventional Commits，且只包含本次改动
