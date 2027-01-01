# WheelTerm 路线图

## 分支工作流

```text
feature/*  ──PR──►  develop  ──发布 PR──►  master (tag vX.Y.Z)
```

| 分支 | 说明 |
|------|------|
| `master` | 稳定发布；CI 必须通过；仅接受自 `develop` 的合并或 hotfix |
| `develop` | 集成主干；**所有初始化与功能 PR 的目标分支** |
| `feature/<简述>` / `cursor/*` | 从 `develop` 创建，完成后删除 |

**功能 PR 目标：`develop`（非 `master`）。**

## 交付状态总览（截至 Phase U4 / v1.0 RC）

| 阶段 | 状态 | 说明 |
|------|------|------|
| Phase 0 — Spike | **已完成** | GPUI + SSH + 隧道 + 终端自绘 Spike 已合入 `develop` |
| Phase 1 — MVP | **已完成** | SSH、隧道、终端、Dock、配置存储 MVP 可用 |
| Phase 2 — 多传输 | **已完成** | Serial / Local Shell / SFTP / ssh2-config 导入 |
| Phase 3 — 增强 | **已完成** | 同步输入、命令面板、锁屏、布局恢复、内存策略、WSL2/Release 构建 |
| Operability | **已完成** | 诊断包、运行时健康、日志目录、Vault/Keyring |
| Testing / E2E Gate | **门禁中** | `windows-e2e.yml`：含 E2E-07 Command Palette（`Ctrl+Shift+P`）等场景 |
| UI Phase U1–U2 | **已完成** | Chrome/Dock、侧栏、欢迎页、活动轨、基础主题 |
| UI Phase U3 | **已完成** | 浅/深色与自定义主题、Keymap 导入导出、`unified_modal_root` 与模态焦点策略 |
| UI Phase U4 | **本批（RC）** | 统一 Profile 弹窗、Local/SSH 真实会话闭环、隧道/SFTP 接线、发布构建拆分 |

**下一里程碑：** `develop` 上四项 CI（`rust`、`gui-compile`、`windows-check`、`windows-e2e`）全绿后，按 [RELEASE-CHECKLIST.md](./RELEASE-CHECKLIST.md) 合并 `master` 打 `v1.0.0`。

## Phase 0 — Spike（技术预研）

**状态：已完成**（见历史文档）

## Phase 1 — MVP

**状态：已完成**

## Phase 2 — 多传输

**状态：已完成**

## Phase 3 — 增强能力

**状态：已完成**

| 能力 | 状态 |
|------|------|
| 同步输入、命令面板、命令发送器 | 已合入 |
| 会话日志、布局/会话恢复、锁屏 | 已合入 |
| 插件架构 ADR | [0002-plugin-architecture.md](./adr/0002-plugin-architecture.md) |
| 性能与内存 | 离屏标签缓存淘汰 + 回滚行数预算 |
| 跨平台构建 | [BUILD-WSL2.md](./BUILD-WSL2.md) + `release-build.yml`（Linux/Windows/macOS 分 job） |

## UI Phase U4 — v1.0 RC 交互闭环

| 交付项 | 状态 |
|--------|------|
| Profile 新建/编辑统一模态表单（SSH/Serial/LocalShell、分组、校验、删除确认） | **本 PR** |
| Local Shell / Serial 经 `SessionBridge` 的 PTY 读写与标签关闭清理 | **本 PR** |
| SSH 会话、Host Key 模态、隧道 `-L/-R/-D` 新建模态与列表启停 | **本 PR** |
| SFTP 侧栏目录浏览空态与导航动作（需 SSH 连接） | **本 PR** |
| `release-build.yml` macOS arm64 / x64 并行 job | **本 PR** |
| `vm/` 单测：Profile 表单、隧道表单、SFTP 浏览、模态焦点 | **本 PR** |

## 版本号约定

- `0.x`：Phase 0–1，API 可 breaking
- `1.0.0`：首个在 `master` 的稳定 tag（RC 在 `develop` 验收）