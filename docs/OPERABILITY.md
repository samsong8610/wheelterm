# WheelTerm 可运维性与日志

本文说明 WheelTerm 的本地目录布局、日志保留策略、脱敏基线，以及常用排障命令。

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

## 保留策略

启动时自动删除 `logs/app/` 与 `logs/crashes/` 下修改时间超过 **14 天** 的普通文件。

## 输出目标

- **文件**：Debug 与 Release 均写入 `logs/app/`（需持有 `WorkerGuard` 直至进程退出）
- **控制台**：debug 构建、无 `gui` feature 的 headless 构建、设置 `WHEELTERM_LOG_CONSOLE`，或使用 `--console-log`

## 脱敏基线

应用日志、panic 崩溃报告与 `--doctor` 输出不得包含：

- 明文密码、passphrase、私钥材料
- 保险库主密码
- 终端原始输入字节（会话日志在 privacy pause 期间不落盘）

允许：脱敏主机/端口、认证方式枚举、SHA-256 指纹、错误码与文件路径。

## 排障命令

```bash
wheelterm --version          # 版本、git commit、target、profile
wheelterm --log-dir          # 当前 logs/app 目录
wheelterm --doctor           # 环境自检（路径、可写性、SQLite/Vault/known_hosts、SSH Agent、串口数量）
wheelterm --log-level debug  # 覆盖默认日志级别
```

启动阶段若 GUI 无法显示（如 `open_window` 失败），Windows 会弹出原生错误对话框并附日志/崩溃目录路径；其他平台在 stderr 打印相同信息。