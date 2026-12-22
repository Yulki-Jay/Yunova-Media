# 多架构镜像构建与发布

`Dockerfile` 保持多阶段 Rust build / Debian runtime；基础镜像已固定多架构 manifest digest。`scripts/yunova-image-build IMAGE:TAG` 使用 Buildx `docker-container` builder 输出 `linux/amd64,linux/arm64` OCI archive，不发布。只有显式 `--push` 且输入 `PUBLISH-YUNOVA` 后才发布到已确认的 `ghcr.io/Yulki-Jay` 项目命名空间。运行者须先取得 registry 权限并确认 tag、许可、镜像内容与生产发布授权。

```bash
scripts/yunova-image-build ghcr.io/Yulki-Jay/yunova-media:0.1.0-dev
# 需另行确认 registry 授权和生产发布范围
scripts/yunova-image-build ghcr.io/Yulki-Jay/yunova-media:0.1.0 --push
```

构建机需原生多节点或可用 QEMU/binfmt 支持。脚本不会静默注册特权 binfmt，也不会变更 Docker 权限。当前环境 daemon socket 权限拒绝，未执行真实 amd64/arm64 构建或发布；不能将脚本存在写成镜像已构建或跨架构通过。发布后须记录 `docker buildx imagetools inspect` 的 manifest digest 与两个架构 digest，并在目标平台完成启动、迁移、真实播放和回滚演练。
