# WheelTerm Phase 0 — Spike 报告

## 解析后的依赖版本（Cargo.lock）

| Crate | 版本 |
|-------|------|
| `gpui-kit` | **1.2.0**（re-export `gpui = 0.3.0`） |
| `russh` | **0.67.1** |
| `alacritty_terminal` | **0.26.0** |
| `fast-socks5` | **1.0.0** |
| `tokio` | **1.x**（workspace） |

Rust toolchain：**1.85+**（`gpui-kit` 传递依赖需要较新 stable；本机验证使用 **1.101.0**）。

## 构建与运行

### 无 GPU（默认 CI / 日常检查）

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### GUI Spike

安装平台依赖后：

**Linux（Ubuntu/Debian 示例）**

```bash
sudo apt-get install -y pkg-config libfontconfig1-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev \
  libegl1-mesa-dev libvulkan-dev
cargo run -p wheelterm-app --features gui
```

**环境变量（快速连接）**

- `WHEELTERM_SSH_PASSWORD` — 密码认证
- `WHEELTERM_SSH_KEY` — 私钥路径

首次连接未知主机：集成测试使用 `TrustUnknownHostVerifier`；桌面 Spike 在 `SessionBridge` 中对临时 `known_hosts` 学习（生产路径见 `StrictHostKeyVerifier` + `KnownHostsPolicy`）。

**macOS / Windows**：使用对应 GPUI 平台 SDK；命令相同，仅系统图形依赖不同。

## 自动化测试结果

在仓库根目录执行 `cargo test --workspace` 应包含：

| 测试 | 说明 |
|------|------|
| `wheelterm-terminal` | Alacritty 引擎 ANSI、damage、高压 `yes` 块 |
| `wheelterm-transport-ssh::integration::*` | 进程内 russh 服务器：双 shell、`-L/-R/-D` 并联、终端背压 |

最近一次 CI 等价命令输出示例：

```text
wheelterm-transport-ssh integration::dual_shell_channels_on_one_connection ... ok
wheelterm-transport-ssh integration::local_remote_dynamic_tunnels_together ... ok
wheelterm-transport-ssh integration::terminal_engine_backpressure_with_ssh_echo ... ok
```

## 手动 UAT 清单（Sam）

1. **双分屏**：`cargo run -p wheelterm-app --features gui`，Quick Connect 填主机/用户，点击 Connect；左侧两标签（Connect + shell-a）与右侧 shell-b 同时有提示/输出。
2. **隧道**：在 Profile/配置中为同一主机添加 `-L`、`-R`、`-D` 各一条（Phase 1 UI 完善前可用集成测试或临时改 `SshTransportConfig.tunnels`）。
3. **中文 IME**：聚焦终端面板，输入法预编辑应显示在面板底部浅色行；提交后仅将最终文字发往 SSH（见 `EntityInputHandler::replace_and_mark_text_in_range`）。
4. **高速输出**：远端执行 `yes` 或大量日志，UI 应保持可点击/可输入（Tokio 专用线程 + 有界 `crossbeam` 通道 + 12ms 合并窗口）。
5. **主机密钥**：篡改 `known_hosts` 中条目后应拒绝连接（`KeyChanged` 日志）；新主机需显式批准策略。

## 架构要点（Phase 0）

- **终端**：`AlacrittyTerminalEngine` 使用 `vte::ansi::Processor::advance`，无本地 PTY `EventLoop`；OSC 52 读默认禁用。
- **SSH**：单 `SshConnection` 多 channel；`TunnelManager` 同时起 `-L/-R/-D`；远程转发白名单校验 `server_channel_open_forwarded_tcpip`。
- **GUI**：`gui` feature 隔离；`SessionBridge` 为 Tokio/smol 桥接。