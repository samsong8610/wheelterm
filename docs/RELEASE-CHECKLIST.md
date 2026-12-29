# Release Checklist（`develop` → `master` / v1.0.0）

供维护者在 **真机 UAT** 完成后合并发行。所有项应在目标平台上勾选并附注日期/执行人。

## A. 代码与 CI

- [ ] `develop` 上最新提交通过 CI：`fmt`、`clippy`、`test`、`gui` compile job
- [ ] 本地四条门禁全部通过（见 [BUILD-WSL2.md](./BUILD-WSL2.md) §5）
- [ ] 无已知 P0/P1 开放 issue 阻塞发布
- [ ] [ROADMAP.md](./ROADMAP.md) 阶段状态与交付一致

## B. 真机 UAT（最少三平台抽样）

### Linux（含 WSL2 + WSLg 可选）

- [ ] SSH 连接、多标签、分屏
- [ ] 隧道 `-L` / `-R` / `-D` smoke
- [ ] 命令面板 `Ctrl+Shift+P`
- [ ] 锁屏 + 保险库主密码
- [ ] 同步输入组增删成员

### Windows（MSVC 原生或 xwin 产物）

- [ ] 同上核心路径
- [ ] DX11/GPU 渲染无崩溃

### macOS

- [ ] Metal 渲染、IME 中文输入抽检
- [ ] keyring 与保险库读写

## C. 安全与数据

- [ ] 首启必须自设保险库主密码或显式选择「仅 Keyring」；不存在任何默认主密码
- [ ] `known_hosts` 与主机密钥变更流程验证
- [ ] 会话日志路径与敏感信息脱敏策略确认

## D. 发布动作

- [ ] 从 `develop` 向 `master` 开 **发布 PR**（禁止在未验收时直接推 `master`）
- [ ] 合并后打 tag：`v1.0.0`
- [ ] 运行 [release-build.yml](../.github/workflows/release-build.yml) 生成三端制品并归档
- [ ] 更新发行说明（变更摘要、已知限制、插件 ADR 0002 范围）

## E. 回滚计划

- [ ] 保留上一稳定 tag 二进制
- [ ] 配置文件 / `profiles.db` / `secrets.vault.json` 向后兼容已验证