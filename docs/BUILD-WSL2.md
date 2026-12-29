# WSL2 与跨平台构建指南

本文档描述在 **WSL2**、**Windows 原生**、**Linux** 与 **macOS** 上构建 WheelTerm（含 `gui` feature）的方式。日常 PR CI 仍走无头 `cargo test`；全平台发布构建见 [`.github/workflows/release-build.yml`](../.github/workflows/release-build.yml)（仅手动触发）。

## 前置：Rust 工具链

```bash
rustup update stable
rustup target list --installed
```

Workspace 要求 **Rust ≥ 1.83**（见根目录 `rust-toolchain.toml`）。

---

## 1. WSL2 → Linux 原生构建（含 GUI / WSLg）

### 1.1 安装依赖（Ubuntu / Debian）

```bash
sudo apt-get update
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y \
  pkg-config cmake build-essential \
  libfontconfig1-dev libfreetype6-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libegl1-mesa-dev libvulkan-dev mesa-vulkan-drivers
```

| 包 | 用途 |
|----|------|
| `pkg-config` / `cmake` / `build-essential` | 原生依赖探测与编译 |
| `libfontconfig1-dev` / `libfreetype6-dev` | 字体渲染 |
| `libxcb-*` / `libxkbcommon*` | X11 / 输入 |
| `libwayland-dev` | Wayland 后端 |
| `libegl1-mesa-dev` / `libvulkan-dev` / `mesa-vulkan-drivers` | GPUI / Vulkan 栈 |

### 1.2 编译与运行（WSLg）

在 **Windows 11 + 默认 WSLg** 下，可直接弹出 GPU 窗口：

```bash
cd /path/to/wheelterm
cargo check -p wheelterm-app --features gui
cargo run -p wheelterm-app --features gui
```

**说明：**

- 确保 `echo $WAYLAND_DISPLAY` 或 `echo $DISPLAY` 在 WSL 会话中已设置（WSLg 通常自动配置）。
- 若黑屏或无法创建 Vulkan 设备，在 Windows 侧更新 GPU 驱动，并在 WSL 内确认 `mesa-vulkan-drivers` 已安装。
- 无显示环境时仍可 `cargo check -p wheelterm-app --features gui` 做链接级验证。

---

## 2. WSL2 → Windows (`x86_64-pc-windows-msvc`) 交叉构建

`gpui` 在 Windows 上走 **MSVC + DirectX 11**，**不推荐** `x86_64-pc-windows-gnu`（MinGW）目标。

### 2.1 在 WSL2 内用 `cargo-xwin` 交叉编译

```bash
# 一次性安装
sudo apt-get update
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y nasm
cargo install cargo-xwin
rustup target add x86_64-pc-windows-msvc

# 交叉链接（从 WSL2 Linux 主机）
cd /path/to/wheelterm
cargo xwin build -p wheelterm-app --features gui --target x86_64-pc-windows-msvc --release
```

`nasm` 为 `aws-lc-sys` 在 `x86_64-pc-windows-msvc` 交叉编译时生成汇编所必需。若暂时无法安装 `nasm`，可临时设置 `AWS_LC_SYS_NO_ASM=1`（性能略差，仅作权宜之计）：

```bash
AWS_LC_SYS_NO_ASM=1 cargo xwin build -p wheelterm-app --features gui --target x86_64-pc-windows-msvc --release
```

产物：`target/x86_64-pc-windows-msvc/release/wheelterm.exe`（`wheelterm-app` crate 的二进制名）。

`cargo-xwin` 会拉取/使用 Windows SDK 与 MSVC 链接器；首次构建时间较长。若缺少权限下载 SDK，可在 **Windows 原生 PowerShell** 中构建（见下）。

### 2.1.1 `gpui_renderer_d3d11` 着色器与 WSL2 交叉编译（重要）

GPUI 在 Windows 上通过 `gpui_renderer_d3d11` 使用 **预编译 HLSL（`.cso`）**。其 `build.rs` 行为如下：

| 构建 host | Profile | 行为 |
|-----------|---------|------|
| **Windows** | debug / release | 调用 Windows SDK 的 `fxc.exe` 编译 `shaders.hlsl` |
| **Linux（含 WSL2）** | **release** | **编译期 `panic`**，除非设置 `GPUI_SHADERS_DIR`（见下） |
| **Linux（含 WSL2）** | **debug** | 写入 **空占位** `.cso`；`cargo check`/链接可通过，但 **真机运行无法创建 D3D11 渲染器** |

占位 debug 产物在运行时会在 `shader_bytes()` 处失败，典型原因链中包含：

`Creating DirectX renderer` → `Creating DirectX render pipelines` → **`gpui_renderer_d3d11 was built without compiled shaders; see build.rs`**

**Release 交叉编译推荐流程**（在 WSL2 内产可在 Windows 11 真机运行的 GUI 包）：

1. 在 **Windows 原生**（或能运行 `fxc.exe` 的环境）先构建一次依赖，收集着色器目录：

   ```powershell
   cargo build -p gpui_renderer_d3d11 --target x86_64-pc-windows-msvc --release
   # 着色器在类似路径（$HASH 为 Cargo 构建目录哈希）：
   # target\x86_64-pc-windows-msvc\release\build\gpui_renderer_d3d11-<hash>\out\
   ```

2. 将该 `out` 目录下全部 `*_vs.cso` / `*_ps.cso`（共 16 个）复制到 WSL2 可访问路径，例如 `/mnt/c/dev/gpui-d3d11-shaders`。

3. 在 WSL2 内 **release** 交叉构建时导出环境变量：

   ```bash
   export GPUI_SHADERS_DIR=/mnt/c/dev/gpui-d3d11-shaders
   cargo xwin build -p wheelterm-app --features gui --target x86_64-pc-windows-msvc --release
   ```

可选：`GPUI_FXC_PATH` 指向 `fxc.exe` 仅在 **Windows host** 上编译 shader 时有效；Linux/WSL2 上 **没有** `fxc.exe`，不能单靠该变量在 WSL2 内编译 shader。

### 2.1.2 真机仍报 `Creating DirectX renderer` 时的排查

完整原因链会写入 `logs/app/` 并出现在启动失败弹窗中（`{:#}` 多行 cause）。在已嵌入合法 `.cso` 的前提下，常见下一层 context 包括：

| 下层 context | 含义与应对 |
|--------------|------------|
| `Creating DirectX render pipelines` + shader/空字节 | 仍为 **未嵌入 shader** 的 debug 交叉产物 → 用上一节 release + `GPUI_SHADERS_DIR` 或 Windows 原生 release 构建 |
| `Creating DirectComposition` / `Setting swap chain for DirectComposition` | RDP、旧驱动或合成器问题 → 设置 `GPUI_DISABLE_DIRECT_COMPOSITION=1`（或 `true`）后重试 |
| `CreateSwapChainForComposition` / `CreateSwapChainForHwnd`（HRESULT） | 显示器/GPU 策略 → 更新显卡驱动；远程桌面可试禁用 DirectComposition |
| `Creating DXGI device` | DXGI 设备封装失败 → 同上，或检查多 GPU 默认适配器 |

`D3D11_CREATE_DEVICE_DEBUG` 仅在 **debug_assertions** 且 DXGI 调试层可用时启用；Sam 安装图形诊断工具后 **release** 构建通常仍不走调试层，不会因缺少调试层单独失败。

**后端切换**：`gpui` / `gpui-kit` **0.3.x** 在 Windows 桌面路径固定为 **D3D11**（`gpui_platform_windows` + `gpui_renderer_d3d11`），**没有** `GPUI_GPU` 或 Cargo feature 可切换到 `wgpu`/WARP；`gpui_renderer_wgpu` 用于 Linux/macOS/Web 等目标。无法在 wheelterm 侧通过环境变量强制软件渲染。

### 2.2 Windows 原生 PowerShell（对照）

在已安装 **Visual Studio Build Tools**（含 C++ 桌面开发与 Windows SDK）的 PowerShell 中：

```powershell
rustup target add x86_64-pc-windows-msvc
cd C:\path\to\wheelterm
cargo build -p wheelterm-app --features gui --release
```

---

## 3. WSL2 → Linux ARM64 (`aarch64-unknown-linux-gnu`)

### 3.1 Headless / core（推荐 CI 与服务器）

不启用 `gui` 时无 GPU 栈依赖：

```bash
sudo apt-get install -y gcc-aarch64-linux-gnu
rustup target add aarch64-unknown-linux-gnu

export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
cargo build --workspace --target aarch64-unknown-linux-gnu --release
cargo test --workspace --target aarch64-unknown-linux-gnu
```

### 3.2 含 GUI 的交叉编译注意项

GPUI 需要目标机上的 **Vulkan / EGL / 字体** 等 sysroot 库，仅交叉链接往往不够：

- 为 `aarch64` 准备 sysroot（如 Debian `multiarch` 或自定义 rootfs），并设置 `PKG_CONFIG_SYSROOT_DIR` / `PKG_CONFIG_PATH`。
- 更稳妥的做法：在 **ARM64 真机或 QEMU 用户态** 上本机 `cargo build -p wheelterm-app --features gui`。
- 日常开发优先交叉 **headless**；GUI ARM 包建议在对应硬件或 `release-build` workflow 的 `linux-arm64` job 中验证。

---

## 4. macOS（`aarch64-apple-darwin` / `x86_64-apple-darwin`）

GPUI 在 macOS 上使用 **Metal** 与 **Apple SDK**，**无法在 WSL2 内完成原生链接**。

| 场景 | 做法 |
|------|------|
| Apple Silicon | 在 macOS 真机：`xcode-select --install`，`rustup target add aarch64-apple-darwin`，`cargo build -p wheelterm-app --features gui --release` |
| Intel Mac | `x86_64-apple-darwin` 同上 |
| 无 Mac 硬件 | 使用 GitHub Actions `macos-latest`（见 `release-build.yml`） |

---

## 5. 本地质量门禁（与 PR 一致）

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p wheelterm-app --features gui
```

---

## 6. 参考

- 技术栈 ADR：[adr/0001-tech-stack.md](./adr/0001-tech-stack.md)
- 发布检查清单：[RELEASE-CHECKLIST.md](./RELEASE-CHECKLIST.md)