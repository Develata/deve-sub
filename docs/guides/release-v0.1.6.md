# Deve Sub v0.1.6 release notes

## 节点和订阅

- 可以手动导入 SOCKS5、HTTP CONNECT 和 HTTPS 代理节点，保留地址、端口、用户名密码及受支持的 TLS 设置。此前被标记为「不支持」的原始条目需要重新导入。
- 常规节点可生成 Mihomo、sing-box、Xray、V2Ray、URI 列表和 Canonical JSON。SOCKS5 链接中的 `socks://` 把目标 DNS 策略交给客户端，`socks5://` 指定本地解析，`socks5h://` 指定代理端解析。后两者可往返生成 URI；选择无法表达该策略的客户端时，兼容性检查会报告原因。Shadowrocket 输出暂不支持这两类代理。[协议与目标格式验收矩阵](https://github.com/Develata/deve-sub/blob/v0.1.6/docs/acceptance/subscription-protocols.md)
- 创建订阅时可以继承模板选择、按条件动态筛选，或固定节点。保存前会预览所选节点和目标格式；缺失、无效或被隔离的链路节点不能进入可交付订阅。

## 从 v0.1.5 升级

本版包含数据库迁移 0029–0031。升级现有实例前，备份数据库并单独保管匹配的原主密钥。停止服务，用新版本执行显式迁移。已有节点的旧库需要先准备并预览安全映射清单，核对将被隔离的节点及其链路，再应用迁移。历史生成缓存需要重新生成后才能分发。回退到 v0.1.5 时，恢复升级前的数据库和对应密钥。[迁移、备份与恢复指南](https://github.com/Develata/deve-sub/blob/v0.1.6/docs/guides/backup-restore.md)

原生 Web 部署请配套安装同一版本的 Linux 二进制和 Web 资源。Docker 部署完成数据迁移后，在原 Compose 项目设置 `DEVE_SUB_IMAGE_TAG=v0.1.6`，保留原数据卷，再拉取镜像并重建服务。[部署说明](https://github.com/Develata/deve-sub/blob/v0.1.6/docs/features/deployment.md) · [完整变更](https://github.com/Develata/deve-sub/compare/v0.1.5...v0.1.6)
