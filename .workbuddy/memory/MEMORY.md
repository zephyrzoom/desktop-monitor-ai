# 项目长期记忆

## 工作方式约定

- **每次改完代码都要自动提交并 push**（用户 2026-10-29 明确要求，无需再问）。
  - 仓库：`origin` = https://github.com/zephyrzoom/desktop-monitor-ai.git
  - 开发分支：`new-ui`（基于 `tauri` 的 UI 改版分支，2026-11-02 起日常开发都在这里），
    推 `origin new-ui`；`tauri` 是 Electron → Tauri 2 的迁移主分支。
  - 提交信息风格：Conventional Commits 前缀（`feat:` / `fix:` / `ci:` / `docs:`）+ 中文描述，
    正文用 `-` 列要点。参考历史：`fix: 日报时间段按本地时区显示`。
  - 提交前跑 `npm run typecheck`；改 Rust 时跑 `cargo check --manifest-path src-tauri/Cargo.toml`。
  - 只 `git add` 明确路径，不用 `git add -A`；`node_modules` / `dist-renderer` /
    `src-tauri/target` / `*.log*` 已在 .gitignore。
  - `.workbuddy/memory/*.md` 是已纳入版本库的工作记忆，随改动一起提交。

## 架构要点

- `src-tauri/`（Rust 主进程全部能力）+ `src/renderer/`（React 19 + Vite）。
- 前端 IPC 收敛在 `src/renderer/src/lib/api.ts`，挂 `window.api`。
- 数据目录 `paths::resolve_data_dir` 优先复用旧 Electron 目录
  （`~/Library/Application Support/desktop-monitor`），表结构与 config.json 不变。
- `tauri.conf.json` 的 CSP 必须保留 `connect-src ipc: http://ipc.localhost`，否则 invoke 全被拦。

## 时间与时区约定（2026-10-29 确立）

- SQLite `strftime('%Y-%m-%dT%H:%M:%f','now')` 是 **UTC**，库里时间戳一律 UTC 存储。
- 读取时必须换算本地：SQL 用 `date(timestamp,'localtime')` /
  `strftime('%H:%M', timestamp,'localtime')`；Rust 用 `analyzer::parse_db_timestamp()`；
  前端日期用 `lib/date.ts` 的 `localDateString()`，**禁止** `toISOString().split('T')[0]`。
- 新增按日期过滤的查询时，别忘了 `'localtime'`，否则会有「凌晨记录归到前一天」的问题。
- 任务记忆（`task_memory`）的活跃窗口以**被分析日期**为基准，不用 `now`：
  `active_task_memories(date, days)`、`expire_stale_task_memories(date, days)`，
  窗口含上界 `<= date`；补算历史日期时不调用过期清理。
- 每日投入写在 `task_memory_day`（PK: memory_id + date），
  `cumulative_duration_ms` / `last_active_date` 由明细派生，
  **不要**再对累计字段做 `+` 加法（重算会翻倍）。

## 版本号约定（2026-10-30 确立）

- `package.json` 的 `version` 是唯一事实来源；**每次打包都会自动 +1 patch**
  （`build` / `build:win` / `build:linux` 前置 `npm run bump`）。
- 递增脚本 `scripts/bump-version.mjs` 同步 package.json / `tauri.conf.json` /
  `Cargo.toml` / `Cargo.lock` 四处，只做文本替换，不要整体重写 JSON。
- 界面展示：侧边栏底部 `version-badge` + 配置页「关于」卡片；
  版本经 `vite define` 的 `__APP_VERSION__` / `__BUILD_TIME__` 注入，
  统一从 `src/renderer/src/lib/version.ts` 取。

## CI 发布约定（2026-11-11 确立）

- `.github/workflows/build.yml`：每次成功构建（分支 push / PR / 手动触发）都把
  Windows 便携 exe + Linux arm64 deb 发布到预发布 Release；tag 按来源固定，
  `continuous-<branch>` / `continuous-pr-<n>`，同名 assets 覆盖更新、下载链接不变。
- 推送 `v*` tag 时改走 `release` job 发正式版；fork PR 因 token 只读跳过发布。
- 旧的 `nightly` Release 已弃用（不再自动更新）。
