# WheelTerm 路线图

## 分支工作流

```text
feature/*  ──PR──►  develop  ──发布 PR──►  master (tag vX.Y.Z)
```

| 分支 | 说明 |
|------|------|
| `master` | 稳定发布；CI 必须通过；仅接受自 `develop` 的合并或 hotfix |
| `develop` | 集成主干；**所有初始化与功能 PR 的目标分支** |
| `feature/<简述>` | 从 `develop` 创建，完成后删除 |

**本仓库初始化 PR 目标：`develop`（非 `master`）。**

## Phase 0 — Spike（技术预研）

**目标：** 验证 GPUI Kit + SSH + 终端自绘 + 隧道 + 中文 IME 的可行性。

| 工作项 | 说明 |
|--------|------|
| UI | `wheelterm-app` 启用 `gui` feature；gpui-kit Dock 双分屏 |
| 连接 | russh 连接真机；单连接双 shell |
| 隧道 | `-L`、`-R`、`-D` 各一条规则并联 smoke test |
| 终端 | 最小 Canvas/Glyph 绘制；高速 `yes` 输出抽检 |
| 平台 | Windows / macOS / Linux 各一台中文输入抽检 |

### Phase 0 退出标准（必须全部满足）

1. 双分屏同时连接同一 SSH 主机，交互无明显输入延迟恶化。
2. 三类隧道在同一 SSH 会话上可同时工作且可复现。
3. 中文 IME 预编辑与提交在至少两个平台上正确。
4. 团队确认冻结 UI 选型为 gpui-kit（或记录 ADR 变更）。
5. `develop` 上无阻塞性 CI 回归；Spike 代码可隔离在 `gui` feature 或独立模块。

## Phase 1 — MVP

| 里程碑 | 交付 |
|--------|------|
| M1.1 | `SshConnection` 实装 + known_hosts + 认证（密码/密钥） |
| M1.2 | `TunnelManager` 实装 fast-socks5 动态转发 |
| M1.3 | `alacritty_terminal` 接入 `TerminalEngine` |
| M1.4 | Dock 多标签 + 分屏；多行粘贴确认 |
| M1.5 | `SqliteProfileStore` + keyring/保险库 |

**Phase 1 完成：** 可日常使用 SSH + 隧道 + 多分屏；合并到 `develop` 并准备 `master` 首个 tag。

## Phase 2 — 多传输

| 里程碑 | 交付 |
|--------|------|
| M2.1 | `SerialProvider` + tokio-serial；Hex/编码/换行转换 |
| M2.2 | Local Shell（portable-pty）独立 crate + Provider |
| M2.3 | SFTP 面板（russh-sftp）实现 `FileTransferCapable` |
| M2.4 | `ssh2-config` 导入与 ProxyJump 组合 |

## Phase 3 — 增强能力

- 同步输入、命令面板、命令发送器
- 会话日志、布局/会话恢复、锁屏
- 可选插件（gpui-shell / WASM 扩展调研）
- 性能与内存 profiling；回滚与离屏标签缓存策略产品化

## 版本号约定

- `0.x`：Phase 0–1，API 可 breaking
- `1.0.0`：Phase 1 MVP 在 `master` 的首个稳定 tag