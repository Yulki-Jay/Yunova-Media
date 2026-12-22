# PostgreSQL 备份与恢复

M5 交付的命令入口是仓库中的 `scripts/yunova-db-backup`。该脚本使用 PostgreSQL `pg_dump` custom archive (`-Fc`) 和 `pg_restore`；不自动上传、不覆盖现有归档、不保存数据库 URL 到文件，也不备份媒体源文件。建议把 `YUNOVA_BACKUP_DIR` 指向受限、加密的持久卷或离机备份挂载，并另行保护 `YUNOVA_CLOUD_CREDENTIAL_KEY`、数据库凭据和部署配置。

```bash
export DATABASE_URL='postgresql://yunova:...@127.0.0.1:5432/yunova?sslmode=disable'
export YUNOVA_BACKUP_DIR='/var/backups/yunova'
scripts/yunova-db-backup dump
# 也可用 Compose 一次性 profile 执行备份（需配置 YUNOVA_BACKUP_DIR）
docker compose --profile backup run --rm backup
scripts/yunova-db-backup restore /var/backups/yunova/yunova-YYYYMMDDTHHMMSSZ.dump
```

恢复会清理目标库内归档同名对象，执行前须确认该 `DATABASE_URL` 指向专用恢复目标；恢复脚本要求键入 `RESTORE-YUNOVA`。不要对生产数据运行恢复，除非已确认目标、保留应急备份并安排停机窗口。恢复后再显式运行 `yunova-server --migrate`，启动应用并检查 readiness。跨主版本兼容、角色/表空间和全实例全局对象需另用受控 PostgreSQL 运维流程处理；归档只覆盖一个数据库。

备份文件权限为 `0600`，目录为 `0700`。该脚本不设置自动保留/删除策略，部署方应按其保留政策在加密备份存储上管理旧档；恢复来自不可信来源的归档前必须先检查。尚未在真实 Docker/PostgreSQL 卷故障恢复场景执行过端到端演练，RPO/RTO 当前未宣称达标。
