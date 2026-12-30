# WheelTerm 架构说明

## 相关文档

- **[总体 UI 设计规范（v1.0）](./UI-DESIGN.md)**：标准桌面壳层（Menu / Toolbar / Activity Rail / Sidebar / Pane / Status Bar）、双层主题 Token、全局 Keymap Registry 与 U1–U3 路线图。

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

## 8. 测试架构与验收门禁

WheelTerm 采用**四层测试体系**；各层职责与编写方分工如下，作为 `develop` 合并与功能验收的架构基线。

| 层级 | 范围 | 编写与维护 |
|------|------|------------|
| **1. 单元测试（Unit Tests）** | Crate 内纯逻辑、`parse_cli`、脱敏规则、路径与能力枚举等 | **开发者**随每个功能 PR 同步补充 |
| **2. 协议与存储集成测试（Integration Tests）** | SSH/SFTP/ProxyJump、SQLite Profile、`SecretStore`/Vault、known_hosts、隧道与导入等跨模块行为 | **开发者**随每个功能 PR 同步补充 |
| **3. Headless VM 测试** | `wheelterm-app/src/vm/*` 下会话树、连接流、保险库闸门、粘贴确认、布局恢复等 **无 GPU** 状态机与策略 | **开发者**随每个功能 PR 同步补充 |
| **4. 平台 E2E 验收测试（Platform E2E）** | 真机/CI 上对编译产物做 CLI 冒烟、便携目录、诊断包脱敏、GUI 启动与窗口/日志断言；**首批在 Windows 11 本地与 GitHub Actions `windows-latest` 共用同一套验收脚本**（由产品研发经理维护，见下） | **产品研发经理**从产品与架构视角 **独立编写与维护**；不由功能 PR 附带创建或改写 E2E 脚本/workflow |

### 强制研发规范

1. **功能 PR 必须同步测试（层级 1–3）**：新增或变更行为时，开发者须在对应层级补齐或更新测试；缺少相应单元/集成/VM 测试的 PR **不予验收合并**。
2. **E2E 为合并硬门禁（层级 4）**：所有面向 `develop` 的功能 PR 须在 CI 与（适用时）本地跑通 **产品研发经理维护的 E2E 验收套件** 后方可合并。开发者 **不得** 弱化、跳过或伪造 E2E 断言；若 E2E 暴露平台或产品缺陷，应在功能 PR 或独立缺陷 PR 中修至全绿。
3. **CI 分层**：
   - Linux：`CI / rust`（`fmt`、`clippy`、`cargo test --workspace`）、`CI / gui-compile`（`cargo check -p wheelterm-app --features gui`）。
   - Windows：`CI / windows-check`（`cargo check --workspace`、`cargo check -p wheelterm-app --features gui`、**`cargo test --workspace`**），在 `windows-latest` 上守住 Windows 单测与集成测试；平台 E2E workflow 由产品研发经理单独维护，与本节 1–3 层互补。

详见 [`OPERABILITY.md`](OPERABILITY.md)（日志与诊断包契约）及 Headless VM 模块注释。

## 9. 分支与发布（架构治理）

- 功能 PR → **`develop`**；仅发布候选合并 → **`master`**。
- Workspace 版本与 `master` tag 对齐；`develop` 使用 `0.1.0` 预发布迭代。

详见 [`ROADMAP.md`](ROADMAP.md) 与根目录 [`README.md`](../README.md)。