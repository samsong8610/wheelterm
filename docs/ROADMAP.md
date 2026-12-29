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

## 交付状态总览（截至 Phase 3 Batch 2）

| 阶段 | 状态 | 说明 |
|------|------|------|
| Phase 0 — Spike | **已完成** | GPUI + SSH + 隧道 + 终端自绘 Spike 已合入 `develop` |
| Phase 1 — MVP | **已完成** | SSH、隧道、终端、Dock、配置存储 MVP 可用 |
| Phase 2 — 多传输 | **已完成** | Serial / Local Shell / SFTP / ssh2-config 导入 |
| Phase 3 — 增强 | **进行中** | Batch 1 GUI 接线 + Batch 2 产品化与文档收尾 |
| Phase 3 Batch 2 | **本批交付** | WSL2 构建文档、release workflow、命令面板/锁屏/同步输入、内存策略、ADR 0002 |

**下一里程碑：** `develop` 真机 UAT 后按 [RELEASE-CHECKLIST.md](./RELEASE-CHECKLIST.md) 合并 `master` 打 `v1.0.0`。

## Phase 0 — Spike（技术预研）

**目标：** 验证 GPUI Kit + SSH + 终端自绘 + 隧道 + 中文 IME 的可行性。

**状态：已完成**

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

**状态：已完成**

| 里程碑 | 交付 |
|--------|------|
| M1.1 | `SshConnection` 实装 + known_hosts + 认证（密码/密钥） |
| M1.2 | `TunnelManager` 实装 fast-socks5 动态转发 |
| M1.3 | `alacritty_terminal` 接入 `TerminalEngine` |
| M1.4 | Dock 多标签 + 分屏；多行粘贴确认 |
| M1.5 | `SqliteProfileStore` + keyring/保险库 |

**Phase 1 完成：** 可日常使用 SSH + 隧道 + 多分屏；合并到 `develop` 并准备 `master` 首个 tag。

## Phase 2 — 多传输

**状态：已完成**

| 里程碑 | 交付 |
|--------|------|
| M2.1 | `SerialProvider` + tokio-serial；Hex/编码/换行转换 |
| M2.2 | Local Shell（portable-pty）独立 crate + Provider |
| M2.3 | SFTP 面板（russh-sftp）实现 `FileTransferCapable` |
| M2.4 | `ssh2-config` 导入与 ProxyJump 组合 |

## Phase 3 — 增强能力

**状态：Batch 2 收尾中（功能已接线，待 UAT）**

| 能力 | 状态 |
|------|------|
| 同步输入、命令面板、命令发送器 | 已合入（Batch 1/2 GUI 快捷键与组管理） |
| 会话日志、布局/会话恢复、锁屏 | 已合入（锁屏 + 保险库联动） |
| 插件架构 ADR | [0002-plugin-architecture.md](./adr/0002-plugin-architecture.md) |
| 性能与内存 | 离屏标签缓存淘汰 + 回滚行数预算（`wheelterm-terminal` / `wheelterm-app`） |
| 跨平台构建 | [BUILD-WSL2.md](./BUILD-WSL2.md) + `release-build.yml` |

## 版本号约定

- `0.x`：Phase 0–1，API 可 breaking
- `1.0.0`：Phase 1 MVP 在 `master` 的首个稳定 tag