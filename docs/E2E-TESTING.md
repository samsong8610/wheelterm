# WheelTerm Windows E2E 验收测试 / Windows E2E Acceptance

产品视角的黑盒验收套件，验证 **PRD** 与 **OPERABILITY** 中的可运维能力（`--version`、`--log-dir`、`--doctor`、脱敏诊断包、GUI 便携日志与主窗口），不修改 `crates/` 源码即可完成验收。

## 场景一览 | Scenarios

| ID | 验收点 | 产品依据 |
|----|--------|----------|
| **E2E-01** | `--version` 退出码 0，含 `wheelterm` 与 `x86_64-pc-windows-msvc` | 运维排障命令 |
| **E2E-02** | `--log-dir` 解析路径落在 exe 同目录 `logs/app`（便携布局） | OPERABILITY §数据根目录 |
| **E2E-03** | `--doctor` 报告 `windows` 与可写根目录，无凭证类敏感串 | OPERABILITY §脱敏基线 |
| **E2E-04** | `--export-diagnostics` zip 含 `version.txt`/`doctor.txt`，**绝不**打包 6 类敏感占位文件 | OPERABILITY §诊断包 |
| **E2E-05** | 真实 GUI 进程、主窗口标题含 WheelTerm、应用日志含 `main window opened successfully`、无 crash 日志、截图归档 | MVP 可启动验收 |

脚本路径：`tests/e2e/windows/smoke.ps1`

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
- 产物目录默认 `e2e-artifacts\windows\`：`wheelterm-windows-startup.png`、`logs\`（沙箱内日志副本）。

任一场景失败时脚本 **退出码非 0**，控制台打印 `PASS`/`FAIL` 汇总表。

### E2E-05 图形环境说明

- 需要可交互桌面（本地 Windows 11 或 CI 的 `windows-latest` 会话）。
- 若远程桌面 / 旧驱动导致 DirectComposition 失败，应用日志 `logs/app/` 中会有完整错误链；可先设置环境变量后重试（与 [BUILD-WSL2.md](./BUILD-WSL2.md) 一致）：

  ```powershell
  $env:GPUI_DISABLE_DIRECT_COMPOSITION = '1'
  pwsh -NoProfile -ExecutionPolicy Bypass -File tests/e2e/windows/smoke.ps1 ...
  ```

- **不要**为通过 E2E-05 而伪造断言；CI 失败时请下载制品查看 `logs/` 与截图。

## CI（GitHub Actions）

工作流：`.github/workflows/windows-e2e.yml`（名称 **Windows E2E**）

- **触发：** 针对 `develop` 的 `pull_request`，以及 `workflow_dispatch`。
- **步骤：** checkout → Rust MSVC 工具链 → `cargo build ... gui ... release` → 运行 `smoke.ps1` → 上传制品 `wheelterm-windows-e2e-artifacts`（`if: always()`）。

### 查看 CI 结果与制品

1. 打开 PR 的 **Checks** → **Windows E2E** job。
2. 展开 **Run Windows product acceptance smoke tests**，查看 `E2E-01` … `E2E-05` 行。
3. 若失败，在 job 页 **Artifacts** 下载 `wheelterm-windows-e2e-artifacts`，检查：
   - `wheelterm-windows-startup.png`
   - `logs/app/`、`logs/crashes/` 原文

## 与开发任务的关系

本套件为 **独立黑盒验收标准**：PR 合入 `develop` 前应 **Windows E2E** 全绿；与 `cargo test`/Linux CI 互补，专门覆盖 Windows 便携路径与 GUI 启动路径。