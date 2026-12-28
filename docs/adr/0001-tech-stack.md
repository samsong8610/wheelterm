# ADR 0001：WheelTerm 技术栈选型

- **状态：** 已接受（2026-12）
- **背景：** 见仓库内调研纪要（`uploads/research-brief` / 团队 Rust GPU UI & SSH 调研）

## 决策摘要

| 领域 | 选择 | 主要备选 |
|------|------|----------|
| UI | **gpui + gpui-kit** | Slint、Iced/libcosmic、Makepad |
| SSH | **russh** (+ fast-socks5, ssh2-config) | ssh2 (libssh2) |
| 终端引擎 | **alacritty_terminal** | wezterm-term |
| 存储 | **rusqlite** + **keyring** + **Argon2/XChaCha20** 保险库 | sqlx |

## UI：gpui + gpui-kit

### 理由

- GPUI 已独立发布 crates.io（0.3.x）；gpui-kit 固定 GPUI 版本并 re-export，降低双版本 GPUI 风险。
- **Dock**（可序列化分屏）、DataTable、Dialog、Input（含 IME）与 WheelTerm 多标签终端场景高度重合。
- Apache-2.0；与项目许可证一致。

### 风险与缓解

| 风险 | 缓解 |
|------|------|
| GPUI pre-1.0 API 变动 | 通过 gpui-kit 间接依赖；锁定 lockfile；UI 仅限 `wheelterm-app` |
| smol vs Tokio 双运行时 | 专用 Tokio runtime + 有界 channel（见 ARCHITECTURE） |
| Linux 传递依赖 patch | 跟进 gpui-kit README；CI 多发行版矩阵（后续） |

### 未选 Slint

- API 与许可（GPLv3 / Royalty-free 署名）对闭源分发与终端自绘集成成本更高；保留为 ADR 复检候选。

## SSH：russh

### 理由

- 原生 **Tokio 异步**，契合多会话、多隧道并发。
- 密码、公钥、证书、ProxyJump 组合空间足够；动态 SOCKS5 由 fast-socks5 补齐。

### 风险与缓解

| 风险 | 缓解 |
|------|------|
| 0.x 版本波动 | crate 内锁定版本；封装在 `wheelterm-transport-ssh` |
| `check_server_key` 默认拒绝 | 应用层 known_hosts（强制） |
| Agent 确认问题 | 转发默认关；若内置 agent 需审计 `confirm` 路径 |

### 未选 ssh2

- libssh2 C 依赖与异步模型不如 russh 贴合；可作为兼容层候补，非主路径。

## 终端：alacritty_terminal

### 理由

- 依赖面小、损坏区域 API 清晰，适合 GPU 自绘。
- `wheelterm-terminal::TerminalEngine` 已隔离实现。

### 风险与缓解

| 风险 | 缓解 |
|------|------|
| 无内置 Kitty 图片 / Sixel | Phase 3 再评估 wezterm-term |
| 宽字符 / Emoji 宽度 | UI 网格对齐单测 +  golden 样例 |

## 存储：rusqlite + keyring + 保险库

### 理由

- 桌面单机 SQLite 足够；`bundled` 简化 CI。
- keyring 4.x 需显式 feature 选后端；无密钥环时用主密码保险库（便携模式）。

### 风险与缓解

| 风险 | 缓解 |
|------|------|
| keyring 平台差异 | 能力探测 + 回落保险库 |
| SQLCipher 可选 | 敏感字段不进 SQLite 明文，仅放 vault/keyring |

## 后续审查触发条件

- GPUI 1.0 或 gpui-kit 2.x 大版本升级
- russh 1.0 或安全公告
- MVP 必须支持终端内图片协议

届时应新增 ADR 0002+ 或修订本 ADR 状态为「已取代」。