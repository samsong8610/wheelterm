# WheelTerm 可运维性与日志

本文说明 WheelTerm 的本地目录布局、日志保留策略、脱敏基线、诊断包导出、动态日志级别与运行态健康视图，以及常用排障命令。

## 数据根目录

| 平台 | 默认根目录 |
|------|------------|
| **Windows** | `wheelterm.exe` 所在目录；若该目录不可写（如 `Program Files`），自动回退到 `%LOCALAPPDATA%\wheelterm`，并写入一条 `WARN` 日志 |
| **Linux** | `~/.local/share/wheelterm`（`dirs::data_local_dir()`） |
| **macOS** | `~/Library/Application Support/wheelterm` |

### 子目录与文件

```
<root>/
  profiles.db
  secrets.vault.json
  known_hosts
  logs/
    app/           # 应用运行日志（按天滚动）
    crashes/       # panic / 启动致命错误报告
    sessions/      # 终端会话日志（SessionLoggerMiddleware）
```

- 应用日志：`logs/app/wheelterm.YYYY-MM-DD`（`tracing-appender` 的 `rolling::daily` 命名，**无** `.log` 后缀）
- 崩溃报告：`logs/crashes/crash-YYYYMMDD-HHMMSS.log`
- 会话日志：默认 `logs/sessions/active-session.log`

## 日志级别

优先级（高 → 低）：

1. `--log-level <trace|debug|info|warn|error>`
2. 环境变量 `WHEELTERM_LOG`
3. 环境变量 `RUST_LOG`
4. 默认 `info`

### 运行时动态调整（无需重启）

GUI **命令面板**（`Ctrl+Shift+P`）或状态栏运维入口可选择 **Log Level: …**（`error` / `warn` / `info` / `debug` / `trace`）。实现基于 `tracing_subscriber::reload::Layer`，修改后立即作用于文件与控制台的 `EnvFilter`。

## 保留策略

启动时自动删除 `logs/app/` 与 `logs/crashes/` 下修改时间超过 **14 天** 的普通文件。

诊断包导出（见下）仅包含上述两个目录中 **最近 7 天** 内修改的日志文件。

## 输出目标

- **文件**：Debug 与 Release 均写入 `logs/app/`（需持有 `WorkerGuard` 直至进程退出）
- **控制台**：debug 构建、无 `gui` feature 的 headless 构建、设置 `WHEELTERM_LOG_CONSOLE`，或使用 `--console-log`

## 脱敏基线

应用日志、panic 崩溃报告、`--doctor` 输出与 **诊断包** 均不得包含：

- 明文密码、passphrase、私钥材料
- 保险库主密码
- `profiles.db`、`secrets.vault.json`、`known_hosts`
- `logs/sessions/` 下会话转录
- 任意 `.key` / `.pem` 文件
- 终端原始输入字节（会话日志在 privacy pause 期间不落盘）

允许：脱敏主机/端口、认证方式枚举、SHA-256 指纹、错误码与文件路径。

## 一键导出脱敏诊断包

在 GUI 命令面板或状态栏 **Diag ZIP**，或 headless 下：

```bash
wheelterm --export-diagnostics
```

将在数据根目录生成：

`wheelterm-diagnostics-YYYYMMDD-HHMMSS.zip`

内容包括：

- `version.txt` — 与 `--version` 相同的信息
- `doctor.txt` — `--doctor` 环境自检报告
- `logs/app/`、`logs/crashes/` 中最近 **7 天** 内的文件（相对路径写入 zip）

敏感路径在打包前经 `bundle_entry_allowed` 校验；单元测试对故意放置的敏感文件断言 zip 内绝不出现。

zip 使用纯 Rust `deflate`（`zip` crate，`default-features = false`），Linux/Windows 无额外系统压缩库依赖。

## 打开日志目录

命令面板 **Open Logs Folder** 或状态栏 **Logs**，异步调用系统文件管理器打开 `paths.logs_app_dir()`：

| 平台 | 命令 |
|------|------|
| Windows | `explorer <dir>` |
| macOS | `open <dir>` |
| Linux | `xdg-open <dir>` |

若启动失败，状态栏显示完整日志目录路径，便于手动打开。

### GUI 启动致命错误

当主窗口或图形子系统初始化失败时：

- **文件日志**（`logs/app/`）记录 `error_chain`（anyhow 完整 `{:#}` 原因链）与 `error_debug`（调试表示），不再仅保留顶层 `Creating DirectX renderer` 一句。
- **Windows** 会弹出 `MessageBoxW`，正文含摘要、完整原因链及日志目录路径。
- WSL2 交叉编译 Windows GUI 时若未嵌入 D3D11 着色器，原因链中通常会出现 `gpui_renderer_d3d11 was built without compiled shaders`；见 [BUILD-WSL2.md](./BUILD-WSL2.md) 第 2.1.1 节。

## 运行态健康视图

命令面板 **Show Runtime Health** 或状态栏 **Health** 打开运行态摘要模态框；状态栏另有一行短摘要（SSH 连接数、终端通道数、隧道数、当前日志级别、最近通知）。

`RuntimeHealthSnapshot`（headless 可测）聚合：

- 活跃 SSH 连接数、终端通道数
- 活跃隧道数与上下行字节累计
- 断连事件计数
- 离屏终端 scrollback 内存策略（active/inactive 行数、离屏 tab 数）
- 当前日志级别与 `logs/app` 路径
- 最近一条状态/告警摘要

## 排障命令

```bash
wheelterm --version              # 版本、git commit、target、profile
wheelterm --log-dir              # 当前 logs/app 目录
wheelterm --doctor               # 环境自检（路径、可写性、SQLite/Vault/known_hosts、SSH Agent、串口数量）
wheelterm --export-diagnostics   # 导出脱敏诊断 zip（路径打印到 stdout）
wheelterm --log-level debug      # 覆盖默认日志级别（启动时）
```

启动阶段若 GUI 无法显示（如 `open_window` 失败），Windows 会弹出原生错误对话框并附日志/崩溃目录路径；其他平台在 stderr 打印相同信息。