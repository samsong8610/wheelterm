# WheelTerm 产品需求文档（PRD）

## 1. 产品愿景

WheelTerm 是 **Wheel** 系列的首款产品：用 **Rust + GPU UI** 打造高性能、可扩展的远程连接工作台，覆盖 SSH、端口转发、终端多标签分屏，并平滑扩展到串口调试、本地 Shell 与 SFTP 文件传输。

目标用户：日常通过 SSH 管理服务器、需要隧道与多会话并排对比的开发者与 SRE。

**English tagline:** *A fast, GPU-rendered terminal client that treats SSH, tunnels, and future transports as first-class plugins.*

## 2. 竞品借鉴

### WindTerm

- 单应用集成 SSH、串口、本地 Shell、SFTP/SCP 与多种文件传输协议。
- 交互：会话树、分屏、同步输入、命令面板、粘贴确认、会话恢复与布局记忆。
- 产品取向：低延迟、可控内存；厂商宣称动态内存压缩（作为非功能目标参考，需自测验证）。

### Tabby

- **配置与运行时分离**：`Profile` / `ProfileGroup` + 每协议 `ProfileProvider`。
- **统一会话接口**：`BaseSession` 管理读写、resize、生命周期；SSH 连接层与 Shell 会话层拆分。
- **中间件栈**：OSC、登录脚本等横切逻辑不污染传输实现。
- **能力拆分**：隧道、Vault、FileProvider 独立于「打开终端」主路径。

WheelTerm 采纳：**ConnectionProvider 注册表**、**TerminalSession** 与可选 **TunnelCapable / FileTransferCapable**，避免「上帝接口」。

## 3. 路线图阶段（功能）

| 阶段 | 名称 | 交付物 |
|------|------|--------|
| **Phase 0** | Spike | GPUI Kit 双分屏 + 真机 SSH 烟雾测试；三种隧道并联；Win/macOS/Linux 中文 IME 抽检 |
| **Phase 1** | MVP | SSH + `-L/-R/-D` + Dock 多标签分屏 + known_hosts + 配置持久化 |
| **Phase 2** | 多传输 | Serial（tokio-serial）、Local Shell（portable-pty）、SFTP（russh-sftp） |
| **Phase 3** | 增强 | 会话同步输入、命令面板、插件/脚本、高级主题与无障碍打磨 |

详细里程碑见 [`ROADMAP.md`](ROADMAP.md)。

## 4. MVP 功能需求（Phase 1）

### 4.1 连接与会话

- 基于 Profile 的 SSH 连接（主机、端口、用户名、认证方式占位）。
- 单 SSH 连接 **多路复用**：多个终端标签、隧道、后续 SFTP 共享同一 `SshConnection`。
- 终端：基于 `alacritty_terminal`（经 `TerminalEngine`），支持 resize、滚动回滚上限、选区与鼠标上报（UI 层）。

### 4.2 隧道

- **本地转发 `-L`**：本地监听 → `direct-tcpip`。
- **远程转发 `-R`**：`tcpip-forward` + 转发通道回调校验。
- **动态 `-D`**：`fast-socks5` 本地 SOCKS5 → SSH direct-tcpip。
- 隧道可独立于某一终端标签存在；断线重连后按 Profile 规则重建。

### 4.3 UI

- gpui-kit **Dock**：可拖拽标签、嵌套分屏、布局序列化（Phase 1 末或 Phase 3 完善）。
- 多行粘贴确认、括号粘贴（Bracketed Paste）策略可配置。

### 4.4 配置与密钥

- SQLite 存储 Profile、分组、隧道规则、非敏感选项。
- 密码/私钥：`keyring` 优先；无系统密钥环时使用主密码保险库。

## 5. 非功能需求

| 维度 | 要求 |
|------|------|
| **性能** | 高速输出场景下 UI 保持可交互；终端脏区合并重绘，避免每字节全屏刷新。 |
| **内存** | 回滚缓冲区可配置上限；非可见标签可丢弃超额缓存（参考 Tabby 8MiB 思路，数值可配置）。 |
| **安全** | 严格 `known_hosts`；Agent 转发默认关；OSC 52 **读取**默认禁；多行粘贴确认；隧道默认 bind `127.0.0.1`。 |
| **可维护性** | Transport / Terminal / Capability 解耦，新增 Serial 不改 `wheelterm-app` 骨架。 |
| **CI** | 无 GPU 环境下 `cargo check/test/clippy` 全绿；UI 依赖经由 `gui` feature 门禁。 |

## 6. 范围外（当前 PRD）

- Telnet、原始 TCP、ZMODEM 等 WindTerm 全量协议（列入 Phase 3+ 候选）。
- 内置插件市场与 Web 扩展运行时（gpui-shell 为可选远期能力）。

## 7. 成功标准（MVP 验收）

1. 连接测试服务器，打开至少 2 个并行 Shell 标签，共享一条 SSH。
2. 同时启用 L/R/D 三类隧道且流量可达。
3. Dock 分屏显示两路会话，布局关闭重开后可恢复（若 Phase 1 含布局持久化）。
4. 主机密钥变更时阻断连接并提示；首次连接展示 SHA256 指纹确认。
5. `cargo test --workspace` 与 CI 三项检查通过。