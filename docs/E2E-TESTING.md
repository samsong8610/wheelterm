# WheelTerm Windows E2E 验收测试 / Windows E2E Acceptance

产品视角的黑盒验收套件，验证 **PRD** 与 **OPERABILITY** 中的可运维能力（`--version`、`--log-dir`、`--doctor`、脱敏诊断包、GUI 便携日志与主窗口），以及首期 GUI 交互旅程（保险库首次运行、命令面板、Profile 模态、本机 ConPTY、主题切换、干净退出），不修改 `crates/` 源码即可完成验收。

## 场景一览 | Scenarios

| ID | 验收点 | 产品依据 |
|----|--------|----------|
| **E2E-01** | `--version` 退出码 0，含 `wheelterm` 与 `x86_64-pc-windows-msvc` | 运维排障命令 |
| **E2E-02** | `--log-dir` 解析路径落在 exe 同目录 `logs/app`（便携布局） | OPERABILITY §数据根目录 |
| **E2E-03** | `--doctor` 报告 `windows` 与可写根目录，无凭证类敏感串 | OPERABILITY §脱敏基线 |
| **E2E-04** | **独立沙箱**内 `--export-diagnostics` zip 含 `version.txt`/`doctor.txt`，**绝不**打包 6 类敏感占位文件 | OPERABILITY §诊断包 |
| **E2E-05a** | **全新沙箱**（无 `secrets.vault.json`）：GUI 启动、标题含 WheelTerm、进程存活 ≥5s、无 crash、全窗口截图 `wheelterm-windows-first-run.png`（首次运行保险库向导） | MVP 可启动验收 |
| **E2E-05b** | **已有保险库沙箱**（含 `secrets.vault.json`）：GUI 启动并存活、无 crash、全窗口截图 `wheelterm-windows-locked.png`（`WheelTerm Locked` 遮罩） | 保险库锁定路径 |
| **E2E-06** | 在 05a 进程上点击 **Use System Keyring Only**（内存态 opt-out，**无** marker 文件）：不创建 `secrets.vault.json`、截图 `wheelterm-windows-welcome.png` **SHA-256 必须与 first-run 不同** | 首次运行 Keyring 路径 |
| **E2E-07** | `Ctrl+Shift+P` 打开命令面板并截图 `wheelterm-windows-palette.png`（**SHA-256 必须与 welcome 不同**），`Escape` 后进程健康 | 命令面板快捷键 |
| **E2E-08** | 干净关闭 GUI：`logs/crashes/` 为 0、`logs/app/wheelterm.*` 含正常启动与 profile bootstrap 日志、无 panic/fatal（在 09～11 之后执行） | 可运维退出与日志 |
| **E2E-09** | Welcome 工作区点击 **New SSH Profile** 打开 `ProfileModalUi`，截图 `wheelterm-windows-profile-modal.png`（SHA-256 **必须**与 welcome 不同），`Escape` 关闭且进程健康 | 统一 Profile 编辑器 |
| **E2E-10** | Welcome **Open Local Shell Profile** → 填写名称并保存 → 侧栏打开 profile：**Windows ConPTY**（默认 `cmd.exe`）渲染，截图 `wheelterm-windows-localshell.png`（SHA-256 与 welcome **及** profile-modal 均不同，`logs/crashes/` 为 0） | 本机 Shell 标签页 |
| **E2E-11** | **View → Theme: WheelTerm Light**（命令面板 `WheelTerm Light` 为回退），截图 `wheelterm-windows-light-theme.png`：哈希与先前画面不同，且相对 welcome 的**侧栏 chrome 采样**（或全帧）平均亮度显著升高 | 主题切换 |

默认键位说明（只读对照 `keymap_registry.rs`）：`NewSshSession` / `NewLocalShell` **未**绑定 `Ctrl+N` / `Ctrl+T`；E2E-09/10 使用 Welcome 面板按钮；E2E-11 使用命令面板（与 `command_palette.rs` 中 `Theme: WheelTerm Light` 条目一致）。

脚本路径：

- `tests/e2e/windows/smoke.ps1` — E2E-01～05b 与编排
- `tests/e2e/windows/interactive.ps1` — E2E-06～11（由 smoke 点源加载；**E2E-11 在 E2E-10 之前**于 Welcome 工作区执行以便亮度断言；E2E-08 在最后）

### 沙箱隔离说明

- **CLI 沙箱**（E2E-01～03）：临时目录仅复制 `wheelterm.exe`，无预先放置的 `secrets.vault.json`。
- **诊断沙箱**（E2E-04）：单独临时目录，仅用于敏感占位文件与 `--export-diagnostics`，不影响 GUI 场景。
- **首次运行沙箱**（E2E-05a、06～11）：干净数据根，验证 `Initialize Vault Master Password` 向导。
- **锁定沙箱**（E2E-05b）：仅预置 `secrets.vault.json`，验证锁定遮罩。

## 本地运行 (Windows 11)

**前置：** 已安装 [Rust stable](https://rustup.rs/) 与 **PowerShell 7+** (`pwsh`)。

在仓库根目录：

```powershell
cargo build -p wheelterm-app --features gui --release --target x86_64-pc-windows-msvc
pwsh -NoProfile -ExecutionPolicy Bypass -File tests/e2e/windows/smoke.ps1 `
  -ExePath target/x86_64-pc-windows-msvc/release/wheelterm.exe `
  -ArtifactsDir e2e-artifacts/windows
```

- 未传 `-ExePath` 时，脚本依次查找 `target\x86_64-pc-windows-msvc\release\wheelterm.exe` 与 `target\release\wheelterm.exe`。
- 测试会将 `wheelterm.exe` **复制到独立临时沙箱**再执行，避免污染仓库并验证 Windows「exe 同目录」便携数据根。
- 产物目录默认 `e2e-artifacts\windows\`：

| 制品 | 说明 |
|------|------|
| `wheelterm-windows-first-run.png` | 首次运行保险库向导全窗口截图 |
| `wheelterm-windows-locked.png` | 已有保险库锁定遮罩全窗口截图 |
| `wheelterm-windows-welcome.png` | Keyring-only 解锁后 Welcome 工作区 |
| `wheelterm-windows-palette.png` | 命令面板打开状态 |
| `wheelterm-windows-profile-modal.png` | 统一 Profile 编辑器（SSH 新建） |
| `wheelterm-windows-localshell.png` | 本机 ConPTY 标签页 |
| `wheelterm-windows-light-theme.png` | WheelTerm Light 主题全窗口 |
| `logs/` | 沙箱内 `logs/app`、`logs/crashes` 副本 |

任一场景失败时脚本 **退出码非 0**，控制台打印 `PASS`/`FAIL` 汇总表。

### GUI / 截图环境说明

- 需要可交互桌面（本地 Windows 11 或 CI 的 `windows-latest` 会话）。
- 全窗口截图通过 Win32 `GetWindowRect` 匹配实际客户区尺寸，并以 `PrintWindow(..., PW_RENDERFULLCONTENT)` 捕获，避免固定 1280×720 裁切底栏。
- 交互步骤使用 `SetForegroundWindow`、`SendInput`（键盘/鼠标）驱动 GPUI 焦点窗口。
- E2E-11 对 PNG 顶栏菜单带（约 5.5% 高度全宽；及相对 localshell 同区 / 全帧回退）做稀疏采样平均亮度（sRGB 加权），要求相对 `wheelterm-windows-welcome.png` 至少约 **+12** 亮度单位，避免 ConPTY 黑底或「假绿」仅凭哈希偶然通过。
- 若远程桌面 / 旧驱动导致 DirectComposition 失败，应用日志 `logs/app/` 中会有完整错误链；可先设置环境变量后重试（与 [BUILD-WSL2.md](./BUILD-WSL2.md) 一致）：

  ```powershell
  $env:GPUI_DISABLE_DIRECT_COMPOSITION = '1'
  pwsh -NoProfile -ExecutionPolicy Bypass -File tests/e2e/windows/smoke.ps1 ...
  ```

- **不要**为通过 E2E 而伪造断言；CI 失败时请下载制品查看 `logs/` 与截图。

## CI（GitHub Actions）

工作流：`.github/workflows/windows-e2e.yml`（名称 **Windows E2E**）

- **触发：** 针对 `develop` 的 `pull_request`，以及 `workflow_dispatch`。
- **步骤：** checkout → Rust MSVC 工具链 → `cargo build ... gui ... release` → 运行 `smoke.ps1`（E2E-01～11）→ 上传制品 `wheelterm-windows-e2e-artifacts`（`if: always()`）。

### 查看 CI 结果与制品

1. 打开 PR 的 **Checks** → **Windows E2E** job。
2. 展开 **Run Windows product acceptance smoke tests**，查看 `E2E-01` … `E2E-11` 行。
3. 若失败，在 job 页 **Artifacts** 下载 `wheelterm-windows-e2e-artifacts`，检查七张 PNG 与 `logs/app/`、`logs/crashes/` 原文。

## 与开发任务的关系

本套件为 **独立黑盒验收标准**：PR 合入 `develop` 前应 **Windows E2E** 全绿；与 `cargo test`/Linux CI 互补，专门覆盖 Windows 便携路径、GUI 启动与 Step 2/3 交互旅程。