# Phase 1 MVP — User Acceptance Test（真机）

在 **Windows / macOS / Linux** 各至少一台开发机上，使用 `cargo run -p wheelterm-app --features gui` 启动桌面版 WheelTerm，逐项勾选。

## 准备

- [ ] 本机可 SSH 的测试主机（或 Docker `sshd`）一台，已知账号；另备一台用于「主机密钥变更」实验。
- [ ] 清空或备份 `~/.wheelterm/known_hosts` 与 `~/.wheelterm/profiles.db`（可选，便于首次连接测试）。
- [ ] 系统密钥环可用（或接受 fallback service `wheelterm`）。

## 1. Profile 与会话树

- [ ] 侧栏 **+ New SSH Profile** 创建配置：主机、端口、用户名、认证方式（密码 / 私钥+口令 / SSH Agent）。
- [ ] 保存后 SQLite 中仅有 `password_secret_ref` / `private_key_passphrase_secret_ref`，无明文密码字段。
- [ ] **Agent 转发** 默认为关（表单未开启；存储字段为 `false`）。
- [ ] 点击 Profile 打开终端标签并建立 SSH。
- [ ] 同一 Profile 已连接时，**New multiplexed shell** 在同一 SSH 上打开第二个标签，无需二次 TCP 握手。
- [ ] 编辑、删除 Profile；删除后密钥环中对应 secret 被移除。

## 2. Dock 与终端

- [ ] 多标签切换；**Split H / Split V** 产生分屏布局（底部状态条按钮）。
- [ ] 关闭标签释放 shell；无活动 shell 且无隧道时会话断开。
- [ ] 滚动回滚（终端内滚轮）、**Ctrl+F** 搜索栏、字面量/正则匹配与 F3/Ctrl+G 导航（见实现）。
- [ ] 选区复制（Ctrl+C 捕获引擎选区）。
- [ ] 多行粘贴弹出确认（行数 + 预览）；确认后发送并尊重 Bracketed Paste。

## 3. 安全

- [ ] 首次连接未知主机：展示 **SHA256** 指纹确认；同意后写入 `~/.wheelterm/known_hosts` 并重连成功。
- [ ] 篡改 `known_hosts` 对应条目后连接被 **硬阻断**，并显示主机密钥变更警告。

## 4. 隧道

- [ ] 隧道面板列出活动 `-L` / `-R` / `-D` 规则及连接数、上下行流量。
- [ ] 从面板添加 loopback 绑定隧道（默认 `127.0.0.1`）并验证流量。
- [ ] 关闭单条隧道后列表与统计更新。

## 5. 回归（开发机）

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo check -p wheelterm-app --features gui`

## 签署

| 平台 | 测试人 | 日期 | 通过 |
|------|--------|------|------|
|      |        |      |      |