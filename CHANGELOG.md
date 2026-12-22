# 更新日志

本项目采用产品发布版本策略：日常修改升级第三位，大更新显式升级第二位，稳定版发布显式升级第一位。日志结构参考 Keep a Changelog；兼容性变化由正文明确说明，见 ADR-012。

每条记录由 `scripts/release.ps1` 在发布时自动写入，格式为：版本与日期标题、一行提交标题、变更文件统计与文件清单。

## [Unreleased]

## [0.6.110] - 2026-12-22

- feat(ui): 支持按需显示复选框的任务拖选

变更文件：新增 0、修改 10、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.109] - 2026-12-22

- fix(ui): 按目录边界折行显示保存路径

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.108] - 2026-12-22

- fix(ui): 消除设置弹窗居中时的垂直抖动

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.107] - 2026-12-22

- fix(ui): 统一全局控件尺寸与页面副栏对齐

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/intake.rs`
- 修改 `crates/ui/src/kit.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.106] - 2026-12-20

- feat(ui): 将设置改为带平滑导航的居中中控台

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.105] - 2026-12-20

- feat(ui): 在任务详情展示传输统计与等待分析

变更文件：新增 1、修改 17、删除 0

- 新增 `crates/engine/src/metrics.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/transfer/tests.rs`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.104] - 2026-12-20

- feat(engine): 按网络故障与恢复情况自适应并发

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.103] - 2026-12-20

- feat(engine): 按写入吞吐动态划分条件范围请求

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.102] - 2026-12-20

- feat(ui): 按完成时间筛选并管理下载历史

变更文件：新增 0、修改 10、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.101] - 2026-12-20

- style(ui): 修正完成操作设置的赋值格式

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/pages.rs`

## [0.6.100] - 2026-12-20

- feat(app): 支持配置下载完成后的自动操作

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.99] - 2026-12-20

- feat(ui): 在统计中心按创建时间汇总任务结果

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.98] - 2026-12-20

- feat(ui): 支持勾选可见任务批量管理

变更文件：新增 0、修改 10、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.97] - 2026-12-20

- feat(engine): 按磁盘卷实时预警全队列空间风险

变更文件：新增 1、修改 15、删除 0

- 新增 `crates/engine/src/space.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/engine/src/target.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.96] - 2026-12-20

- feat(ui): 基于本地错误分类提供下载恢复建议

变更文件：新增 0、修改 13、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/logging.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.95] - 2026-12-20

- feat(app): 按文件类型自动选择下载目录

变更文件：新增 0、修改 14、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/engine/src/target.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/intake.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.94] - 2026-12-20

- feat(engine): 支持失效链接替换后安全续传

变更文件：新增 0、修改 15、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/tests.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.93] - 2026-12-20

- feat(ui): 支持已下载文件的手动 SHA-256 校验

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/updater.rs`
- 修改 `crates/engine/src/target.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.92] - 2026-12-20

- feat(ui): 识别已有下载并默认跳过重复链接

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/intake.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.91] - 2026-12-20

- feat(ui): 支持新建及调整任务优先级

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.90] - 2026-12-20

- feat(ui): 支持持久化单任务限速

变更文件：新增 0、修改 16、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/domain/src/record.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/schema.sql`
- 修改 `crates/storage/src/tests.rs`
- 修改 `crates/ui/src/command.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.89] - 2026-12-19

- feat(app): 记录脱敏异常退出诊断

变更文件：新增 1、修改 6、删除 0

- 新增 `crates/app/tests/diagnostics.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/logging.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`

## [0.6.88] - 2026-12-19

- feat(storage): 记录任务库操作结果

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/storage/Cargo.toml`
- 修改 `crates/storage/src/lib.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `src/lib.rs`
- 修改 `tests/lite.rs`

## [0.6.87] - 2026-12-19

- feat(engine): 追踪传输与续传异常

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`

## [0.6.86] - 2026-12-19

- feat(engine): 记录调度器事务确认事件

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/logging.rs`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`

## [0.6.85] - 2026-12-19

- feat(app): 记录应用生命周期异常

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/instance.rs`
- 修改 `crates/app/src/releases.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/Cargo.toml`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `src/main.rs`

## [0.6.84] - 2026-12-19

- feat(app): 接入带字段白名单的异步滚动日志

变更文件：新增 1、修改 9、删除 0

- 新增 `crates/app/src/logging.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/lib.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `src/main.rs`

## [0.6.83] - 2026-12-19

- docs(adr): 确定进程级结构化诊断契约

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.82] - 2026-12-19

- feat(ui): 嵌入 Win11 高分多尺寸程序与任务栏图标并升级应用内品牌标识

变更文件：新增 3、修改 9、删除 0

- 新增 `assets/rainfall.ico`
- 新增 `assets/rainfall.rc`
- 新增 `build.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/kit.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `crates/ui/src/theme.rs`
- 修改 `crates/ui/src/update_ui.rs`

## [0.6.81] - 2026-12-19

- feat(app): 重绘高分超采样现代品牌图标与 Windows 托盘动态进度图标

变更文件：新增 1、修改 6、删除 0

- 新增 `crates/app/src/brand.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`

## [0.6.80] - 2026-12-19

- feat(ui): 新增双行虚拟任务卡片视图并支持在设置中自由切换

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.79] - 2026-12-19

- feat(app): 新增下载列表视图模式配置（表格 / 双行任务卡片）

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/settings.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.78] - 2026-12-19

- fix(ui): 精简下载任务表表头高度与列间距并移除底部横向滚动条

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`

## [0.6.77] - 2026-12-19

- fix(ui): 修复深色主题下开关按钮过白失真问题并统一清晰激活态配色

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/kit.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `crates/ui/src/theme.rs`

## [0.6.76] - 2026-12-19

- feat(ui): 移除液态玻璃背景硬边圆圈并重构高通透光学玻璃材质

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/kit.rs`
- 修改 `crates/ui/src/theme.rs`

## [0.6.75] - 2026-12-19

- fix(ui): 提高分段滑块移动时的明度对比

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/theme.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.74] - 2026-12-19

- fix(ui): 分卡构建设置页以避免主线程栈溢出

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.73] - 2026-12-19

- fix(ui): 统一 13px 基准下全界面按钮与分段控件尺寸并修正液态玻璃分段槽对比度

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/hero.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/intake.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `crates/ui/src/theme.rs`

## [0.6.72] - 2026-12-19

- feat(ui): 优化设置页自适应宽屏卡片布局并移除冗余页首标题

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.71] - 2026-12-19

- fix(ui): 点击详情抽屉外部任意区域时自动关闭抽屉

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.70] - 2026-12-19

- fix(ui): 优化液态玻璃下按钮圆角、留白比例与文字对比度

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/theme.rs`

## [0.6.69] - 2026-12-18

- feat(ui): 新增左下角状态栏更新徽标、更新说明弹窗与一键重启安装交互

变更文件：新增 1、修改 7、删除 0

- 新增 `crates/ui/src/update_ui.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.68] - 2026-12-18

- feat(app): 在主进程退出释放单实例锁后接力执行更新安装

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `src/main.rs`

## [0.6.67] - 2026-12-18

- feat(app): 新增自更新校验下载器、纯 Rust ZIP 解压与重启替换脚本引擎

变更文件：新增 1、修改 10、删除 0

- 新增 `crates/app/src/updater.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/releases.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.66] - 2026-12-18

- feat(ui): 新增剪贴板自动识别弹窗、Ctrl+V 粘贴与拖放链接文件识别

变更文件：新增 1、修改 12、删除 0

- 新增 `crates/ui/src/intake.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.65] - 2026-12-18

- fix(ui): 修复 Windows 长路径前缀导致打开所在文件夹无法定位文件的问题

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/command.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/inspector.rs`

## [0.6.64] - 2026-12-18

- fix(app): 采用滑动时间窗与指数平滑消除实时速率抖动

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/list.rs`

## [0.6.63] - 2026-12-18

- docs(adr): 新增 ADR-032 规范速率平滑、定位、链接识别与自更新安装

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.62] - 2026-12-18

- feat(ui): 新增网络与镜像设置页及实时下载路线测试器

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/hero.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.61] - 2026-12-18

- feat(ui): 添加下载路线角标悬停预览卡并接入列表、新建与详情视图

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/command.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/kit.rs`
- 修改 `crates/ui/src/lib.rs`

## [0.6.60] - 2026-12-18

- feat(app): 持久化网络分流与镜像策略并向界面暴露路线接口

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/settings.rs`

## [0.6.59] - 2026-12-18

- feat(engine): 接入双出口连接池、0 字节镜像失败回退与调度器分流命令

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `crates/engine/src/transfer/tests.rs`

## [0.6.58] - 2026-12-18

- feat(engine): 实现域名分流路由器、镜像站重写引擎并启用 SOCKS5 代理支持

变更文件：新增 1、修改 6、删除 0

- 新增 `crates/engine/src/transfer/routing.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/transfer.rs`

## [0.6.57] - 2026-12-18

- feat(domain): 新增下载路线领域模型并支持 SQLite v1 到 v2 事务迁移

变更文件：新增 1、修改 11、删除 0

- 新增 `crates/domain/src/route.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/domain/Cargo.toml`
- 修改 `crates/domain/src/lib.rs`
- 修改 `crates/domain/src/record.rs`
- 修改 `crates/storage/Cargo.toml`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/schema.sql`
- 修改 `crates/storage/src/tests.rs`

## [0.6.56] - 2026-12-18

- docs(adr): 新增 ADR-031 并同步下载分流、镜像重写与路线可视化规格

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.55] - 2026-12-18

- ci(release): 每次推送仅发布最终升级版本

变更文件：新增 0、修改 10、删除 0

- 修改 `.github/workflows/release.yml`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `scripts/release-plan.ps1`
- 修改 `scripts/test-release.ps1`

## [0.6.54] - 2026-12-18

- feat(ui): 接入材质卡片、柔化输入框、高可读浮层、优化字体与 Toast 通知

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/hero.rs`
- 修改 `crates/ui/src/inspector.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.53] - 2026-12-18

- feat(ui): 优化 gpui-kit 速率面积曲线为自然样条与垂直渐变填充

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/traffic.rs`

## [0.6.52] - 2026-12-18

- feat(ui): 移植材质解耦组件库与高可读磨砂 Toast 通知模块

变更文件：新增 2、修改 5、删除 0

- 新增 `crates/ui/src/kit.rs`
- 新增 `crates/ui/src/toast.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/lib.rs`

## [0.6.51] - 2026-12-18

- feat(ui): 支持亚克力与液态玻璃材质、柔化输入框边框并优化 Windows 字体栈

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/theme.rs`

## [0.6.50] - 2026-12-18

- feat(app): 扩展窗口材质与通知位置偏好并同步设计规格

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/settings.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/08-\350\247\206\350\247\211\344\270\273\351\242\230\344\270\216\351\205\215\350\211\262.md"`

## [0.6.49] - 2026-12-17

- ci(release): 改用 ZIP 分发 Windows 轻量版

变更文件：新增 0、修改 7、删除 0

- 修改 `.github/workflows/release.yml`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.48] - 2026-12-17

- fix(ui): 在检查更新按钮旁显示新版发布链接

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.47] - 2026-12-17

- ci(release): 主分支升版时自动发布 Windows 轻量版

变更文件：新增 2、修改 7、删除 0

- 新增 `.github/workflows/release.yml`
- 新增 `scripts/release-plan.ps1`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.46] - 2026-12-17

- fix(app): 将更新源固定为 Rainfall 官方 GitHub 仓库

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/releases.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.45] - 2026-12-17

- docs(engine): 补充分段写入进度确认的中文注释

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/writer.rs`

## [0.6.44] - 2026-12-17

- docs(agent): 要求每次更新补齐关键逻辑的中文注释

变更文件：新增 0、修改 5、删除 0

- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`

## [0.6.43] - 2026-12-17

- feat(ui): 重构分带统计仪表盘与五种子调色设置页

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.42] - 2026-12-17

- feat(ui): 任务详情改为右侧非模态抽屉并展示分段与校验事实

变更文件：新增 1、修改 7、删除 0

- 新增 `crates/ui/src/inspector.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`

## [0.6.41] - 2026-12-16

- feat(ui): 重构三列胶囊顶栏、双卡英雄概况带与任务表卡片舞台

变更文件：新增 1、修改 10、删除 0

- 新增 `crates/ui/src/hero.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `crates/ui/src/traffic.rs`

## [0.6.40] - 2026-12-16

- feat(ui): 实现集中命令可用性矩阵与字节比例分段进度条

变更文件：新增 1、修改 9、删除 0

- 新增 `crates/ui/src/command.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.39] - 2026-12-16

- feat(ui): 实现五种子派生主题引擎与三套预设色板

变更文件：新增 1、修改 7、删除 0

- 新增 `crates/ui/src/theme.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`

## [0.6.38] - 2026-12-16

- feat(app): 暴露分段只读快照与主题材质偏好

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/engine/src/scheduler.rs`

## [0.6.37] - 2026-12-16

- docs(ui): 参考 Token Monitor 重构多表面界面框架与卡片舞台

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.36] - 2026-12-16

- docs(theme): 按 Token Monitor 建立五种子派生主题与三套预设色板

变更文件：新增 1、修改 6、删除 0

- 新增 `"docs/08-\350\247\206\350\247\211\344\270\273\351\242\230\344\270\216\351\205\215\350\211\262.md"`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `docs/README.md`

## [0.6.35] - 2026-12-15

- build(package): 一键打包单目录轻量版

变更文件：新增 3、修改 7、删除 0

- 新增 `scripts/package.cmd`
- 新增 `scripts/package.ps1`
- 新增 `scripts/test-package.ps1`
- 修改 `.gitignore`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `README.md`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.34] - 2026-12-15

- feat(app): 支持单目录便携轻量版

变更文件：新增 1、修改 12、删除 0

- 新增 `tests/lite.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `src/lib.rs`
- 修改 `src/main.rs`

## [0.6.33] - 2026-12-15

- feat(ui): 右键直接操作指针下的下载任务

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.32] - 2026-12-15

- feat(engine): 移除记录时可选择删除已验证的本地文件

变更文件：新增 1、修改 18、删除 0

- 新增 `crates/engine/src/delete_windows.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/engine/src/target.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.31] - 2026-12-14

- feat(engine): 检测下载文件缺失或被修改

变更文件：新增 0、修改 17、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/domain/src/lib.rs`
- 修改 `crates/domain/src/record.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/target.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.30] - 2026-12-14

- feat(app): 重复启动时唤醒已有 Rainfall 窗口

变更文件：新增 1、修改 12、删除 0

- 新增 `crates/app/src/instance.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `src/main.rs`

## [0.6.29] - 2026-12-14

- fix(app): 保留任务库启动失败的具体原因

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`

## [0.6.28] - 2026-12-14

- feat(app): 启动时检查 GitHub 正式发布版本

变更文件：新增 1、修改 16、删除 0

- 新增 `crates/app/src/releases.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.27] - 2026-12-14

- feat(ui): 支持选择默认下载目录

变更文件：新增 0、修改 10、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/app/src/settings.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.26] - 2026-12-14

- feat(app): 自动保存并恢复用户偏好

变更文件：新增 1、修改 14、删除 0

- 新增 `crates/app/src/settings.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `src/lib.rs`

## [0.6.25] - 2026-12-14

- style(ui): 用连续分栏展示下载概况

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.24] - 2026-12-14

- fix(ui): 改用文字下划线导航消除标签图标贴边

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.23] - 2026-12-14

- feat(ui): 绘制实际下载速度的实时面积图

变更文件：新增 1、修改 10、删除 0

- 新增 `crates/ui/src/traffic.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.22] - 2026-12-14

- feat(ui): 将下载命令与图文导航收进同一行

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.21] - 2026-12-14

- chore(process): 落实工作单元临时文件清理规则

变更文件：新增 0、修改 7、删除 0

- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `scripts/test-release.ps1`

## [0.6.20] - 2026-12-14

- feat(ui): 点击下载行感叹号打开实时任务详情弹窗

变更文件：新增 0、修改 10、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.19] - 2026-12-14

- fix(engine): 按强验证器识别 Hugging Face 临时签名指向的同一对象

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`

## [0.6.18] - 2026-12-14

- fix(engine): 发送产品标识以兼容清华镜像站范围请求

变更文件：新增 0、修改 7、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `tests/stage_one.rs`

## [0.6.17] - 2026-12-14

- test(engine): 增加公网下载跨会话断点验收

变更文件：新增 1、修改 5、删除 0

- 新增 `tests/live.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.16] - 2026-12-14

- test(ui): 经托盘菜单回调验证窗口恢复后的进度

变更文件：新增 0、修改 8、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/soak.rs`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.15] - 2026-12-14

- test(app): 增加四逻辑处理器桌面下载 CPU 对照

变更文件：新增 3、修改 7、删除 0

- 新增 `examples/desktop_cpu.rs`
- 新增 `examples/support/mod.rs`
- 新增 `scripts/desktop-cpu.ps1`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `examples/stage_one.rs`

## [0.6.14] - 2026-12-14

- feat(ui): 允许等待中的任务立即重新排队

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.13] - 2026-12-14

- feat(ui): 为已下载文件接入系统打开与定位命令

变更文件：新增 0、修改 9、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.12] - 2026-12-13

- feat(engine): 排空活动写入后安全移除任务记录

变更文件：新增 0、修改 16、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/tests.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/list.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`
- 修改 `src/lib.rs`

## [0.6.11] - 2026-12-13

- feat(ui): 在设置页调整下载调度参数

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.10] - 2026-12-13

- feat(ui): 补齐下载列表键盘导航与可见行批量快捷键

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `crates/ui/src/pages.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.9] - 2026-12-13

- test(ui): 采样千行滚动时的桌面资源占用

变更文件：新增 3、修改 9、删除 0

- 新增 `crates/ui/examples/desktop_soak.rs`
- 新增 `crates/ui/src/soak.rs`
- 新增 `scripts/desktop-soak.ps1`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/desktop.rs`
- 修改 `crates/ui/Cargo.toml`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.8] - 2026-12-13

- feat(app): 通过 Windows 托盘还原下载快照

变更文件：新增 1、修改 12、删除 0

- 新增 `crates/app/src/desktop.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.6.7] - 2026-12-13

- feat(engine): 按双层配额轮转分发下载带宽

变更文件：新增 1、修改 13、删除 0

- 新增 `crates/engine/src/limiter.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/engine/src/lib.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.6] - 2026-12-13

- feat(engine): 让可恢复失败按预算退避并释放任务槽位

变更文件：新增 1、修改 16、删除 0

- 新增 `crates/engine/src/scheduler/retry.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/domain/src/record.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `crates/engine/src/transfer/tests.rs`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/tests.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.5] - 2026-12-13

- feat(engine): 按优先级分配可调并发槽位

变更文件：新增 0、修改 12、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/src/lib.rs`
- 修改 `crates/domain/src/lib.rs`
- 修改 `crates/domain/src/record.rs`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/scheduler/tests.rs`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/tests.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`

## [0.6.4] - 2026-12-13

- test(engine): 对比单流与四段下载的五轮中位吞吐

变更文件：新增 0、修改 6、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.3] - 2026-12-13

- feat(engine): 断流后仅重试失败段的未写区间

变更文件：新增 0、修改 11、删除 0

- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/parallel.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `crates/engine/tests/stage_two.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.6.2] - 2026-12-13

- feat(engine): 按持久化段表并发下载未完成区间

变更文件：新增 2、修改 8、删除 0

- 新增 `crates/engine/src/transfer/parallel.rs`
- 新增 `crates/engine/tests/stage_two.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/scheduler.rs`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/range.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`

## [0.6.1] - 2026-12-13

- fix(storage): 隔离同名异构任务库以恢复正常启动

变更文件：新增 0、修改 10、删除 0

- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/storage/src/lib.rs`
- 修改 `crates/storage/src/tests.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`
- 修改 `"docs/07-\350\256\276\350\256\241\345\206\263\347\255\226.md"`
- 修改 `src/lib.rs`

## [0.6.0] - 2026-12-13

- feat(ui): 完成阶段一单流下载闭环

变更文件：新增 2、修改 13、删除 0

- 新增 `crates/ui/src/list.rs`
- 新增 `examples/stage_one.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/Cargo.toml`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/draft.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`
- 修改 `src/main.rs`
- 修改 `tests/stage_one.rs`

## [0.5.14] - 2026-12-13

- feat(app): 接通可跨进程恢复的下载会话

变更文件：新增 2、修改 8、删除 0

- 新增 `src/lib.rs`
- 新增 `tests/stage_one.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/app/Cargo.toml`
- 修改 `crates/app/src/lib.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.5.13] - 2026-12-13

- feat(engine): 调度单流任务并在排空落库后确认暂停

变更文件：新增 2、修改 6、删除 0

- 新增 `crates/engine/src/scheduler.rs`
- 新增 `crates/engine/src/scheduler/tests.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/src/lib.rs`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`

## [0.5.12] - 2026-12-13

- feat(engine): 独占创建并核验 Windows 下载目标

变更文件：新增 1、修改 14、删除 0

- 新增 `crates/engine/src/target.rs`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/core/Cargo.toml`
- 修改 `crates/core/src/lib.rs`
- 修改 `crates/domain/Cargo.toml`
- 修改 `crates/domain/src/lib.rs`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/lib.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/02-\346\200\273\344\275\223\346\236\266\346\236\204.md"`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`

## [0.5.11] - 2026-12-13

- feat(engine): 校验单流续传响应后按绝对偏移写入

变更文件：新增 1、修改 8、删除 0

- 新增 `crates/engine/src/transfer/range.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/transfer.rs`
- 修改 `crates/engine/src/transfer/tests.rs`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`

## [0.5.10] - 2026-12-13

- feat(storage): 原子保存单流任务检查点

变更文件：新增 3、修改 9、删除 0

- 新增 `crates/domain/src/record.rs`
- 新增 `crates/storage/src/schema.sql`
- 新增 `crates/storage/src/tests.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/domain/src/lib.rs`
- 修改 `crates/domain/src/segments.rs`
- 修改 `crates/storage/Cargo.toml`
- 修改 `crates/storage/src/lib.rs`
- 修改 `"docs/03-\351\242\206\345\237\237\346\250\241\345\236\213.md"`

## [0.5.9] - 2026-12-13

- feat(ui): 接通三页导航及会话外观设置

变更文件：新增 1、修改 8、删除 0

- 新增 `crates/ui/src/pages.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/src/copy.rs`
- 修改 `crates/ui/src/downloads.rs`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`

## [0.5.8] - 2026-12-13

- feat(ui): 建立阶段一下载窗口与新建草稿交互

变更文件：新增 3、修改 8、删除 0

- 新增 `crates/ui/src/copy.rs`
- 新增 `crates/ui/src/downloads.rs`
- 新增 `crates/ui/src/draft.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/ui/Cargo.toml`
- 修改 `crates/ui/src/lib.rs`
- 修改 `"docs/05-\347\225\214\351\235\242\350\256\276\350\256\241.md"`
- 修改 `src/main.rs`

## [0.5.7] - 2026-12-13

- feat(engine): 实现 HTTP 单流下载到文件

变更文件：新增 2、修改 9、删除 0

- 新增 `crates/engine/src/transfer.rs`
- 新增 `crates/engine/src/transfer/tests.rs`
- 修改 `CHANGELOG.md`
- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `VERSION`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/lib.rs`
- 修改 `"docs/01-\346\212\200\346\234\257\346\240\210.md"`
- 修改 `"docs/04-\344\270\213\350\275\275\345\274\225\346\223\216.md"`
- 修改 `"docs/06-\345\267\245\347\250\213\344\270\216\344\272\244\344\273\230.md"`

## [0.5.6] - 2026-12-13

- fix(process): 统一日常修订号升级规则
- 日常功能、修复、文档及破坏性标记均默认升级第三位；大更新和稳定版发布必须显式选择升级等级。
- 同步 Cargo.lock，拒绝混入已有暂存内容；提交守卫校验暂存版本、更新日志与工作区版本一致性。
- 补充独立临时仓库回归测试及 ADR-012；保留既有提交与标签，仅重新编号未提交的工作单元。

## [0.5.5] - 2026-12-13

- feat(engine): 串行写入有界队列中的数据块

变更文件：新增 2、修改 11、删除 0

- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `CHANGELOG.md`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/lib.rs`
- 新增 `crates/engine/src/writer/tests.rs`
- 新增 `crates/engine/src/writer.rs`
- 修改 `docs/01-技术栈.md`
- 修改 `docs/02-总体架构.md`
- 修改 `docs/04-下载引擎.md`
- 修改 `docs/06-工程与交付.md`
- 修改 `docs/07-设计决策.md`
- 修改 `VERSION`

## [0.5.4] - 2026-12-13

- feat(engine): 按安全续传条件规划分段

变更文件：新增 1、修改 7、删除 0

- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `CHANGELOG.md`
- 修改 `crates/engine/Cargo.toml`
- 修改 `crates/engine/src/lib.rs`
- 新增 `crates/engine/src/planner.rs`
- 修改 `docs/04-下载引擎.md`
- 修改 `VERSION`

## [0.5.3] - 2026-12-13

- feat(domain): 校验分段检查点与绝对进度

变更文件：新增 1、修改 7、删除 0

- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `CHANGELOG.md`
- 修改 `crates/domain/Cargo.toml`
- 修改 `crates/domain/src/lib.rs`
- 新增 `crates/domain/src/segments.rs`
- 修改 `docs/03-领域模型.md`
- 修改 `VERSION`

## [0.5.2] - 2026-12-13

- feat(domain): 实现任务状态迁移判定

变更文件：新增 1、修改 6、删除 0

- 修改 `Cargo.lock`
- 修改 `Cargo.toml`
- 修改 `CHANGELOG.md`
- 修改 `crates/domain/src/lib.rs`
- 新增 `crates/domain/src/state.rs`
- 修改 `docs/03-领域模型.md`
- 修改 `VERSION`

## [0.5.1] - 2026-12-13

- build(workspace): 建立 Rainfall 六层工作区

变更文件：新增 15、修改 6、删除 0

- 修改 `AGENTS.md`
- 新增 `Cargo.lock`
- 新增 `Cargo.toml`
- 修改 `CHANGELOG.md`
- 新增 `crates/app/Cargo.toml`
- 新增 `crates/app/src/lib.rs`
- 新增 `crates/core/Cargo.toml`
- 新增 `crates/core/src/lib.rs`
- 新增 `crates/domain/Cargo.toml`
- 新增 `crates/domain/src/lib.rs`
- 新增 `crates/engine/Cargo.toml`
- 新增 `crates/engine/src/lib.rs`
- 新增 `crates/storage/Cargo.toml`
- 新增 `crates/storage/src/lib.rs`
- 新增 `crates/ui/Cargo.toml`
- 新增 `crates/ui/src/lib.rs`
- 修改 `docs/01-技术栈.md`
- 修改 `docs/02-总体架构.md`
- 修改 `README.md`
- 新增 `src/main.rs`
- 修改 `VERSION`

## [0.5.0] - 2026-12-13

- feat(process): 区分工作单元提交与发布点标签

变更文件：新增 0、修改 5、删除 0

- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `README.md`
- 修改 `VERSION`
- 修改 `scripts/release.ps1`

## [0.4.0] - 2026-12-13

- feat(ui): 按 Argus 重写界面结构与动效规格

变更文件：新增 0、修改 5、删除 0

- 修改 `CHANGELOG.md`
- 修改 `VERSION`
- 修改 `docs/05-界面设计.md`
- 修改 `docs/07-设计决策.md`
- 修改 `docs/README.md`

## [0.3.0] - 2026-12-13

- feat(docs): 重写设计规格并按现代框架重新选型

变更文件：新增 1、修改 10、删除 0

- 新增 `docs/07-设计决策.md`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `VERSION`
- 修改 `docs/01-技术栈.md`
- 修改 `docs/02-总体架构.md`
- 修改 `docs/03-领域模型.md`
- 修改 `docs/04-下载引擎.md`
- 修改 `docs/05-界面设计.md`
- 修改 `docs/06-工程与交付.md`
- 修改 `docs/README.md`

## [0.2.0] - 2026-12-13

- feat(docs): 建立独立设计规格并更新代理约定

变更文件：新增 6、修改 5、删除 0

- 新增 `docs/01-技术栈.md`
- 新增 `docs/02-总体架构.md`
- 新增 `docs/03-领域模型.md`
- 新增 `docs/04-下载引擎.md`
- 新增 `docs/05-界面设计.md`
- 新增 `docs/06-工程与交付.md`
- 修改 `AGENTS.md`
- 修改 `CHANGELOG.md`
- 修改 `README.md`
- 修改 `VERSION`
- 修改 `docs/README.md`

## [0.1.0] - 2026-12-13

- chore: 初始化仓库约定与发布流程

变更文件：新增 13、修改 0、删除 0

- 新增 `.editorconfig`
- 新增 `.gitattributes`
- 新增 `.githooks/pre-commit`
- 新增 `.gitignore`
- 新增 `AGENTS.md`
- 新增 `CHANGELOG.md`
- 新增 `README.md`
- 新增 `VERSION`
- 新增 `docs/README.md`
- 新增 `scripts/install-hooks.cmd`
- 新增 `scripts/install-hooks.ps1`
- 新增 `scripts/release.cmd`
- 新增 `scripts/release.ps1`

