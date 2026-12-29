# ADR 0002：插件扩展架构调研

- **状态：** 已接受（Phase 3 收尾）
- **日期：** 2026-12
- **决策者：** WheelTerm 核心维护者

## 背景

Phase 3 需要可选扩展（自定义面板、协议钩子、主题/命令）而不把不可信代码放进核心进程。需对比 WASM、进程外 RPC 与 gpui-shell 嵌入方案，并划定**安全隔离边界**。

## 备选方案

### A. WASM 插件（WASI / wasmtime）

| 维度 | 评估 |
|------|------|
| 隔离 | 强内存沙箱；能力需显式导入（WASI） |
| 集成 | 与 Tokio SSH/PTY 交互需定义宿主 ABI；GPU 不可直接访问 |
| 分发 | 单 `.wasm` 工件，跨平台一致 |
| 成本 | 绑定层、版本 ABI、调试复杂度中等 |

**适用：** 纯逻辑扩展（命令、过滤器、配置转换），不直接操作 PTY 字节流。

### B. 进程外 RPC（gRPC / stdio JSON / local socket）

| 维度 | 评估 |
|------|------|
| 隔离 | OS 进程边界；崩溃不拖垮 UI |
| 集成 | 与现有 `Provider` / `Capability` trait 对齐，易映射为远端服务 |
| 分发 | 独立二进制 + manifest |
| 成本 | 序列化开销、生命周期与升级管理 |

**适用：** SFTP 工具、堡垒机桥接、企业审批流等**高权限或大型依赖**。

### C. gpui-shell 嵌入（同进程 UI 扩展）

| 维度 | 评估 |
|------|------|
| 隔离 | **弱** — 与主程序共享地址空间 |
| 集成 | 与 gpui-kit 组件最顺；适合第一方/签名的主题与面板 |
| 分发 | 动态库或 compile-time feature |
| 成本 | 低延迟 UI；需信任链（签名 / allowlist） |

**适用：** 官方主题、内部工具条、与 UI 深度绑定的可视化。

## 决策（阶段性）

1. **核心进程**（`wheelterm-app` + transports）保持 **Rust 静态链接**；不把用户 WASM 放进 SSH 密钥与 keyring 句柄所在线程。
2. **短期（v1.0）**：优先 **进程外 RPC** 做“重量级/不可信”扩展试点；manifest 声明能力（`tunnel.read` / `sftp.write` 等），默认拒绝。
3. **中期**：为**无特权**扩展提供 **WASM** 宿主 crate（`wheelterm-plugin-host`），暴露只读配置与已批准的命令发送 API。
4. **第一方 UI**：可用 **gpui-shell 风格** 编译进 `gui` feature 或 `wheelterm-plugin-official` crate，**不**作为第三方默认安装路径。

## 安全隔离边界

```text
┌─────────────────────────────────────────────┐
│ wheelterm-app (trusted, TTY + secrets)       │
│  ├─ keyring / EncryptedVault                 │
│  ├─ russh sessions / tunnels                 │
│  └─ plugin broker ──RPC──► plugin process    │
│         ▲                                    │
│         └── WASM host (no secret handles)     │
└─────────────────────────────────────────────┘
```

- **永不导出：** 主密码、keyring 明文、未脱敏的 `SecretStore` 指针。
- **PTY/SSH 字节流：** 仅 broker 可按 manifest **只读订阅** 或 **注入已确认命令**（与多行粘贴确认同级）。
- **网络：** 插件默认无 egress；需在 manifest 中声明并由用户确认。
- **UI：** 第三方插件 **不得** 直接 `Entity` 注入主 Dock；仅 `PanelSlot` 与命令面板登记项。

## 后果

- v1.0 不强依赖插件运行时；ADR 0002 指导后续 crate 拆分。
- CI 保持无头为主；插件宿主 crate 落地后再增加 `wasm` / `rpc` job。

## 相关文档

- [ARCHITECTURE.md](../ARCHITECTURE.md)
- [ROADMAP.md](../ROADMAP.md)