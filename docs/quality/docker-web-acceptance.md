# Docker Web 验收测试

本清单记录 FileTerm Docker Web 镜像（`apps/tauri/web`）的本地构建与端到端烟雾验收步骤，面向仓库维护者与发布前检查。

## 前置依赖

- Docker
- Python 3
- `playwright`（`sync_playwright`）及本机可用的 Chromium / Chrome

## 运行命令

在仓库根目录构建并执行完整验收（`host` 网络 + 内置 TLS）：

```bash
docker build -f apps/tauri/web/Dockerfile -t fileterm-web:local .
FILETERM_TEST_NETWORK=host FILETERM_TEST_TLS=1 bash apps/tauri/web/tests/run.sh fileterm-web:local
```

其他常用运行方式：

- **默认 `bridge` 烟雾测试**：省略 `FILETERM_TEST_NETWORK=host` 即可运行本地桥接模式检查。
- **macOS 指定 Chrome 路径**：传入 `FILETERM_TEST_CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"`。

## 验收范围

[apps/tauri/web/tests/run.sh](../../apps/tauri/web/tests/run.sh) 会检查以下项目：

1. **纯净原生 Web 镜像**：校验镜像中不包含 `Xvfb`、`x11vnc`、`fluxbox` 或 `websockify`。
2. **首次运行与强制改密**：无部署凭据时验证初始登录与强制修改密码，以及重启后凭据保留。
3. **部署凭据与 Basic Auth**：校验传入 `FILETERM_WEB_USERNAME` / `FILETERM_WEB_PASSWORD` 时的 HTTP Basic Auth 拦截。
4. **最小权限与 Unix socket 边界**：确认容器以 UID `10001` 运行，且 `fileterm-web` 仅监听私有目录下的 `backend.sock`（不直接暴露回环端口 `18420`）。
5. **Web UI 与会话安全**：通过 Playwright 验证新建主机配置、打开本地终端、零控制台/页面报错、`HttpOnly` 会话 Cookie 与同源 `Origin` 校验。
6. **数据卷持久化与可选 TLS**：校验旧 root 权限卷迁移至 `10001:10001` 后的数据持久化，以及 `FILETERM_WEB_TLS=internal` 模式可用。
