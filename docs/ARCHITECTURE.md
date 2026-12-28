# WheelTerm 架构说明

## 1. 设计原则

1. **连接 ≠ 终端**：`ConnectionProvider` 建立传输与会话句柄；`TerminalSession` 只关心字节流与尺寸。
2. **能力可选**：`TunnelCapable`、`FileTransferCapable` 由具体 Transport 实现，核心不强制。
3. **终端可替换**：`wheelterm-terminal::TerminalEngine` 隔离 `alacritty_terminal`，便于测试与将来切换引擎。
4. **UI 与 IO 运行时分离**：russh/Tokio 在专用 runtime；GPUI（smol）侧通过 **有界 channel** 收事件，**合并帧** 后再请求重绘。

## 2. 分层架构

```mermaid
flowchart TB
    subgraph UI["表现层 wheelterm-app (gpui-kit)"]
        Dock[Dock / Tabs / Split]
        TermView[Terminal View Canvas]
        Settings[Profile / Tunnel UI]
    end

    subgraph Core["领域层 wheelterm-core"]
        Profile[Profile / ProfileGroup]
        Registry[ProviderRegistry]
        Traits[ConnectionProvider / TerminalSession]
        Cap[TunnelCapable / FileTransferCapable]
        MW[SessionMiddleware]
    end

    subgraph Services["服务层"]
        Store[wheelterm-storage]
        TermEng[wheelterm-terminal]
    end

    subgraph Transport["传输层"]
        SSH[wheelterm-transport-ssh]
        Serial[wheelterm-transport-serial]
        Future[Local Shell / SFTP crates]
    end

    UI --> Core
    UI --> TermEng
    Core --> Store
    Registry --> SSH
    Registry --> Serial
    Registry --> Future
    SSH --> Traits
    Serial --> Traits
```

## 3. Cargo Workspace 职责

| Crate | 职责 |
|-------|------|
| `wheelterm-core` | 领域模型：`Profile`、`ProfileGroup`、`TransportConfig`、`TunnelRule`；trait：`ConnectionProvider`、`TerminalSession`、`TunnelCapable`、`FileTransferCapable`、`SessionMiddleware`；`ProviderRegistry` |
| `wheelterm-terminal` | `TerminalEngine`、`TerminalEvent`、`DamageRegion`、`ClipboardPolicy` |
| `wheelterm-transport-ssh` | `SshProvider`、`SshConnection` 复用、隧道管理器、`ssh2-config` 导入 |
| `wheelterm-transport-serial` | `SerialProvider`、串口参数与编码/Hex 模式 |
| `wheelterm-storage` | `ProfileStore`、`SecretStore`、SQLite 与加密保险库 |
| `wheelterm-app` | 组装注册表、启动 UI（`gui` feature） |

## 4. 核心抽象

### Profile 与分组

- `Profile`：`schema_version`、`id`、`name`、`group_id`、`transport: TransportConfig`、`behavior_on_session_end`。
- `ProfileGroup`：树形分组 + 可选默认 Profile。

### TransportConfig

- 枚举扩展：`Ssh(SshTransportConfig)`、`Serial(SerialTransportConfig)`；后续增加 `LocalShell` 等 variant，无需改动 UI 契约。

### ConnectionProvider

```text
connect(profile) -> SessionHandle
open_terminal(handle) -> Box<dyn TerminalSession>
```

### 可选 Capability

- `TunnelCapable::open_tunnel / close_tunnel`
- `FileTransferCapable::list_remote_dir`（Phase 2+）

### SessionMiddleware

横切：多行粘贴拦截、OSC 过滤、会话日志、登录脚本。在字节进入 `TerminalEngine` 或写回链路之前链式调用。

## 5. SSH 连接多路复用

```mermaid
sequenceDiagram
    participant App
    participant SshConn as SshConnection
    participant Shell as TerminalSession
    participant Tun as TunnelManager

    App->>SshConn: connect(profile)
  SshConn-->>App: SessionHandle
    App->>Shell: open_terminal(handle)
    App->>Tun: open_tunnel(Local/Dynamic/Remote)
    Note over SshConn: 单条 russh 客户端<br/>多 channel / forward
```

- `TunnelManager` 维护活动规则列表，与终端标签生命周期解耦。
- 远程转发在 `server_channel_open_forwarded_tcpip` 路径做 **目标校验**，拒绝未声明端口的通道。

## 6. smol ↔ Tokio 桥接

| 方向 | 机制 |
|------|------|
| SSH → UI | Tokio task 读 socket → **有界 mpsc** → GPUI 实体 `update`；按时间片或脏区合并 `TerminalEvent` |
| UI → SSH | GPUI 输入 → channel → Tokio 写 channel / 调整 window size |
| 背压 | 队列满时丢弃非关键事件或聚合输出块，并记录 `tracing` 指标 |

**注意：** `alacritty_terminal` 的 PTY EventLoop 用于本地 PTY；SSH 场景直接将网络字节 feed 解析器，PTY 写回事件映射到 SSH channel write。

## 7. 安全基线

| 项 | 默认策略 |
|----|----------|
| 主机密钥 | 实现 `check_server_key` / known_hosts 学习；变更 **阻断**；跳板每一跳独立校验 |
| Agent 转发 | **关闭**；按 Profile 显式开启 |
| OSC 52 | **读**禁止（`ClipboardPolicy.allow_osc52_read = false`）；写可允许并提示 |
| 粘贴 | 多行粘贴确认；支持 Bracketed Paste 发送 |
| 隧道监听 | `127.0.0.1`；远程转发白名单 |
| 配置导入 | `ssh2-config` 未知项与 `ProxyCommand` 需用户确认 |

## 8. 分支与发布（架构治理）

- 功能 PR → **`develop`**；仅发布候选合并 → **`master`**。
- Workspace 版本与 `master` tag 对齐；`develop` 使用 `0.1.0` 预发布迭代。

详见 [`ROADMAP.md`](ROADMAP.md) 与根目录 [`README.md`](../README.md)。