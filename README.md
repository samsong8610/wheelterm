# WheelTerm

**Rust GPU 远程连接客户端** — *A GPU-rendered Rust remote connection client in the Wheel series.*

WheelTerm 是 **Wheel** 工具系列的第一个产品：面向开发者与运维的现代化终端客户端，灵感来自 [WindTerm](https://github.com/kingToolbox/WindTerm) 与 [Tabby](https://github.com/Eugeny/tabby)，采用 Rust 与 GPU 加速 UI，在 SSH、隧道与可扩展传输（串口、本地 Shell、SFTP）之间保持统一体验。

## 特性概览（规划）

- SSH 会话 + 本地（`-L`）/ 远程（`-R`）/ 动态 SOCKS5（`-D`）隧道
- GPUI + gpui-kit：多标签、可分屏 Dock 布局（对标 WindTerm / Tabby 工作流）
- 可插拔连接模型：串口、本地 Shell、SFTP 作为独立 Transport / Capability，无需改动核心与 UI 骨架
- 配置与密钥：`rusqlite` 存配置，`keyring` + 加密保险库存敏感项

## 分支策略

| 分支 | 用途 |
|------|------|
| **`master`** | 默认分支，**稳定、可发布**版本仅合并到此分支。 |
| **`develop`** | **日常开发**集成分支；功能初始化与 PR **先合并到 `develop`**。 |
| **`feature/*`** | 从 `develop` 拉出，完成后 PR 回 `develop`。 |

发布流程：`develop` 经测试与验收后合并到 `master` 并打 tag。详见 [`docs/ROADMAP.md`](docs/ROADMAP.md)。

## 技术栈

| 层次 | 选型（目标） |
|------|----------------|
| UI | [gpui](https://github.com/zed-industries/gpui) + [gpui-kit](https://github.com/longbridge/gpui-kit)（Phase 0 Spike，`gui` feature） |
| SSH / 隧道 | Tokio、[russh](https://github.com/Eugeny/russh)、[fast-socks5](https://github.com/dizda/fast-socks5)、[ssh2-config](https://github.com/mo41/ssh2-config) |
| 终端仿真 | [alacritty_terminal](https://github.com/alacritty/alacritty)（经 `wheelterm-terminal` trait 隔离） |
| 存储 | rusqlite、keyring、Argon2 + XChaCha20Poly1305 保险库 |
| 后续传输 | tokio-serial / serialport、portable-pty |

决策细节见 [`docs/adr/0001-tech-stack.md`](docs/adr/0001-tech-stack.md)。

## 仓库结构

```
.
├── Cargo.toml                 # Workspace 根清单
├── crates/
│   ├── wheelterm-app/         # 可执行入口（默认无头；--features gui 启用 UI Spike）
│   ├── wheelterm-core/        # Profile、Trait、Provider 注册表
│   ├── wheelterm-terminal/    # TerminalEngine 抽象
│   ├── wheelterm-transport-ssh/
│   ├── wheelterm-transport-serial/
│   └── wheelterm-storage/     # ProfileStore / SecretStore
└── docs/
    ├── PRD.md
    ├── ARCHITECTURE.md
    ├── ROADMAP.md
    └── adr/
```

## 开发命令

环境：**Rust stable**（workspace `rust-version = "1.83"`，建议使用 `rustup update stable`）。

```bash
# 格式化（CI 使用 check）
cargo fmt --all

# 静态分析
cargo clippy --workspace --all-targets -- -D warnings

# 测试（无 GPU 依赖）
cargo test --workspace

# 编译整个 workspace
cargo check --workspace

# Phase 0：带 GUI feature 的本地 Spike（需 GPU 栈，CI 默认不启用）
cargo run -p wheelterm-app --features gui
```

## 文档

- [产品需求 PRD](docs/PRD.md)
- [架构说明](docs/ARCHITECTURE.md)
- [路线图](docs/ROADMAP.md)

## 许可证

Apache-2.0，见 [LICENSE](LICENSE)。