# WheelTerm 总体 UI 设计规范（v1.0 定稿）

本文档沉淀 WheelTerm 桌面客户端的标准交互壳层、双层主题 Token、全局 Keymap Registry，以及 Phase U1–U3 演进路线。Phase U1 在代码中的落地以 `crates/wheelterm-app/src/vm/` 下的 headless 模型与 `gui/` 下的 GPUI 装配为准。

## 1. 标准桌面交互壳层

### 1.1 布局自上而下

| 区域 | 逻辑高度 / 宽度 | 说明 |
|------|-----------------|------|
| Menu Bar | 28px | Windows / Linux：窗口内顶栏，`File / Edit / Session / View / Tools / Help`；macOS：`App::set_menus` 系统原生顶栏 |
| Toolbar | 36px | 纯图标按钮 28×28，四组 + 竖分隔线 |
| 主行 | flex-1 | Activity Rail 44px + 可拖拽 Sidebar（默认 260px，220–420px）+ 终端工作区 |
| Status Bar | 28px | 连接/主机/协议等信息；轻量 Logs / Diag / Health / Lock |

### 1.2 Toolbar 分组

1. 新建/连接：New SSH、Local Shell、Import SSH Config  
2. 分屏/同步：Split Right、Split Down、Sync Input（开态高亮 + 底条）  
3. 面板：Toggle Sidebar、Command Palette  
4. 安全/诊断：Lock、Health、Logs、Diagnostics ZIP  

悬停 Tooltip：`功能名称 (当前快捷键)`，无绑定则仅显示功能名。数据来自 **Keymap Registry**。

### 1.3 Activity Rail 与 Sidebar

- **三视图**：`Sessions`、`Tunnels`、`SFTP`（U1 不含 Commands 片段视图）。  
- 点击切换侧栏内容；再次点击当前激活项折叠侧栏。  
- Sidebar 右缘 4–6px 拖拽热区，宽度持久化至 `workspace_layout.chrome_json`。  
- SFTP 未连接时展示空态引导（见 `gui/sftp_panel.rs`）。

### 1.4 分屏 Pane

- 水平/垂直分割线 4–6px 热区，热区中央可见 **1px** 主题分割线（hover/拖拽高亮 `primary`）；Pane 最小 **200×120** 逻辑像素。  
- 双击分割线复位 **50/50**（`vm::reset_split_ratio`），比例随 `layout_restore` 持久化。  
- 新建分栏默认仅展示 **Welcome 空态**（快捷创建 SSH / Local Shell）；新会话标签落入当前焦点分栏（`DockSessionRegistry::tab_focus_path`）。

### 1.4.1 终端标签与侧栏

- 可关闭终端标签在标签栏右侧显示 **×**（Welcome 标签不可关）。  
- 侧栏折叠时隐藏 sidebar 宽度拖拽条与竖向分割线（`ChromeLayoutState::sidebar_resize_handle_visible`）。

### 1.4.2 弹窗按钮顺序（U9）

底栏操作按钮组整体右对齐（`justify_end`，按钮间距 `8px` / `gap_2()`），组内**主操作**（Save / Apply / Create / Confirm / Unlock / Trust 等）在左、**取消 / 跳过**在右：`[               [Save] [Cancel]]`。

编辑态存在危险操作（如 Delete）时，危险按钮单独置于底栏最左侧；右侧仍保持 `[主操作] [取消]` 紧凑分组（`justify_between()`：左侧 Delete，右侧 `flex_row` + `gap_2()` 的 Save / Cancel），勿将 Save 与 Cancel 拉到两端对齐。

### 1.4.3 主题与 Keymap 入口（U9）

- **View 菜单**不再包含 Theme / Keymap 项；主题与键位预设统一在 **`Edit → Settings`**（`Ctrl+,`）与命令面板。  
- 命令面板仍保留 **`Theme: WheelTerm Light` / `Theme: WheelTerm Dark`** 等快捷项（兼容 Windows E2E-11）。

### 1.5 Status Bar（U1）

自 Toolbar / Menu 迁出：Split、Cmd Palette 等操作键；左侧会话/编码/行列就绪态，右侧隧道数、Sync 徽标、Health、日志与锁屏入口。

### 1.6 HiDPI 与缩放

- 布局尺寸统一 `gpui::px` 逻辑像素。  
- 初始窗口尺寸按工作区钳位（`clamp_window_size`）。  
- **Ctrl+=** / **Ctrl+-** / **Ctrl+0** 应用内缩放（`UiZoomState`，步进与范围见 `shell_chrome.rs`）。

## 2. 双层主题 Token

### 2.1 UI 壳层语义色

定义于 `vm::theme_tokens::UiShellTokens`：background、foreground、primary、status_bar、activity_rail、toolbar 等。

### 2.2 终端 16 色 ANSI

定义于 `vm::theme_tokens::AnsiPalette`（normal + bright 共 16 色）。

### 2.3 U1 / U2 / U3

| 阶段 | 主题 |
|------|------|
| **U1** | 默认完整映射 **`WheelTerm Dark`**（`WheelTermTheme::wheelterm_dark()`），GUI 通过 `ThemeLoader` / `ui_theme.rs` 引用，避免组件硬编码色值 |
| **U2** | 壳层与终端色联动细化（滚动条、选中行等） |
| **U3** | 浅色主题 + 外部 JSON/TOML 自定义主题加载（`ThemeLoader::custom_path` 扩展点已预留） |

## 3. 全局 Keymap Registry

实现：`vm::keymap_registry::KeymapRegistry`。

### 3.1 五套预设

1. WheelTerm Default  
2. VS Code  
3. Zed  
4. Visual Studio  
5. Eclipse  

`set_preset` 整体切换；`set_override` 单键覆写。

### 3.2 默认规则（WheelTerm Default）

- 常用菜单 **`Ctrl+字母`**，高级项加 `Shift`。  
- **分屏**：`Ctrl+\` 水平 / 左右；`Ctrl+Shift+\` 垂直 / 上下（macOS 为 `Cmd` 等价修饰）。  
- **命令面板**：默认 **`Ctrl+P`**；**`Ctrl+Shift+P`** 恒可作为别名（兼容 VS Code 预设与 **Windows E2E-07**）。  
- **新建 SSH Profile**：**`Ctrl+N`**（macOS **`Cmd+N`**）打开统一 Profile 编辑器（SSH 默认协议）。  
- **快速本地终端**：**`Ctrl+T`**（macOS **`Cmd+T`**）在主 Dock 打开新的 Local Shell 标签页（不经过 Profile 表单）。侧栏 **`+ New Local Shell Profile`** 仍用于保存可复用 Profile。  
- **PTY 策略**：`KeymapScope` 区分全局与焦点终端；`pty_rules` 配置透传/拦截，**`Ctrl+F` 默认由应用拦截**。

### 3.3 动态展示

Menu 下拉项与 Toolbar `title`/Tooltip 从 `KeymapRegistry::primary_binding` / `tooltip_label` 读取。

## 4. Phase 路线图

| Phase | 范围 |
|-------|------|
| **U1** | 本文档壳层骨架、WheelTerm Dark Token、Keymap Registry、Activity Rail 三视图、Status/Toolbar 重构、Command Palette 限高滚动、VM 单测 |
| **U2** | 菜单原生动作完整接线、Sidebar 拖拽与分屏热区 GUI 抛光、终端内搜索与 Ctrl+F 行为 |
| **U3** | 浅色主题、外部主题文件、Keymap 导入导出 |

## 5. 代码索引

- 主题：`vm/theme_tokens.rs`，`gui/ui_theme.rs`  
- 快捷键：`vm/keymap_registry.rs`  
- 壳层尺寸/缩放/侧栏：`vm/shell_chrome.rs`，`vm/shell_layout.rs`  
- 布局持久化：`vm/layout_restore.rs`，`wheelterm-storage` `workspace_layout.chrome_json`  
- GUI：`gui/menu_bar.rs`，`gui/toolbar.rs`，`gui/activity_rail.rs`，`gui/dock_shell.rs`