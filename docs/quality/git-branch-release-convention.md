# Git Branch and Release Convention

FileTerm 采用标准 GitHub 流程：所有功能、修复和版本号更新先通过 Pull Request 合入 `main`；`release/*` 仅保存从 `main` 切出的、用于打包发布的不可变版本快照。

## Branch responsibilities

- `main`：最新稳定基线，也是所有常规 Pull Request 的目标分支。
- `feat/*`、`fix/*`、`chore/*`：日常开发分支，完成验证后通过 Pull Request 合入 `main`。
- `release/<version>`：从包含目标版本号的 `main` 创建，只用于发布检查、tag 和打包；不接收常规功能开发。
- `hotfix/*`：已发布版本的紧急修复分支，修复后通过 Pull Request 合入 `main`。

## Release flow

1. 在功能、修复或版本分支完成改动；版本号只修改根 `package.json`，随后运行 `npm run sync:version`。
2. 提 Pull Request 到 `main`，确认类型检查、测试和依赖审计通过。PR 和 main 推送均不自动打包桌面安装包或构建 Docker 镜像。
3. 合并 Pull Request 后，从最新 `main` 创建并推送 `release/<version>`。
4. 在该 release 分支对应提交创建 `v<version>` tag 并推送；GitHub Actions 验证 tag 位于 `release/*` 后执行桌面各平台打包，并构建和测试 Linux `amd64` / `arm64` Docker 镜像。通过测试的镜像用相同 tag 发布到 Docker Hub 和 GHCR。
5. 稳定版本 tag（如 `v1.0.0`）创建正式 GitHub Release；带预发布后缀的 tag（如 `v1.0.1-beta.1`）创建 prerelease。

发布时直接构建正式产物，无需先打无签名测试包。遇到临时故障可用 `gh run rerun <run-id> --failed` 重跑失败任务。若需修改代码，按新版本流程发布，保留已有发布快照和标签。

### Docker Web 镜像发布

- 推送受校验的 `v*` tag 后，同一 GitHub Actions 运行会同步构建并测试 Linux `amd64` / `arm64` Docker 镜像；验收通过后在 Docker Hub 与 GHCR 各发布一个包含 AMD64 / ARM64 的多架构镜像 tag，不拆分成两个架构版本 tag。
- 两个 Docker 架构各用原生 runner 构建一次。构建结果先按 digest 暂存到 GHCR，冒烟测试从同一个 digest 拉取。只有两个架构都通过测试，才发布两个镜像仓库的版本 tag，然后更新滚动频道 tag。
- 每个版本保留各自的版本 tag（例如 `v2.3.4-beta.15`、`v2.3.4`），并同步更新滚动频道 tag：预发布版本更新 `beta`（不移动 `latest`）；正式版本同时更新 `latest` 与 `beta`，使跟踪 `:beta` 的容器也能平滑升级到正式版。
- 发布作业使用 GitHub Actions 仓库变量 `DOCKERHUB_USERNAME` 与 Secret `DOCKERHUB_TOKEN`（具备 Read & Write 权限的 Docker Hub PAT）。Docker Hub 仓库与 GHCR package 需保持公开，以便用户匿名拉取。

### Linux 安装检查重试

- 手动触发的 Linux package test 分开运行原生包构建和 Ubuntu 22.04 / Debian 11 安装检查。安装检查重跑时会复用已上传的原生包。
- 手动检查和 Release 使用同一个安装检查脚本。Ubuntu 优先使用 Azure 镜像，Debian 11 优先使用 Debian 归档。识别到临时 APT 下载错误时切换备用源，其他安装错误立即失败。
- 本仓库分支当前的 Linux package test 第一次运行遇到并标记临时 APT 故障时，默认分支上的 **Retry temporary Linux package failures** 会在同一个提交上重跑对应的失败任务，最多自动重跑一次。仍需手动重试时，可以选 **Re-run failed jobs** 或执行 `gh run rerun <run-id> --failed`，无需重新推提交。

## Release notes 与贡献者展示

### 正文格式

每个版本可以新增 `docs/release-notes/release-notes-<version>.md`，例如 `docs/release-notes/release-notes-2.2.0-beta.1.md`；正文结构可参考仓库中现有的 `docs/release-notes/release-notes-*.md` 文件：

- 版本简介
- 更新重点
- 主要 PR 与问题修复
- 使用提示、反馈渠道或其他发布说明

正文中不要添加手写的 `### Contributors`、贡献者名单或头像链接。贡献者区域由 GitHub 根据本次 Release 的提交和 Pull Request 自动生成，避免手工名单与实际变更不一致。

### 自动生成规则

发布 workflow 始终调用 `gh release create --generate-notes`。如果存在版本说明文件，文件内容通过 `--notes` 作为自定义正文传入；不要改回只使用 `--notes-file`。这样 GitHub 会在自定义正文之后继续生成 `What's Changed`、`Full Changelog` 和带头像的 `Contributors` 区域。

发布完成后打开 Release 页面确认：自定义正文存在，且 GitHub 自动生成的贡献者头像区域也存在。

## Guardrails

- 不直接向 `main` 或 `release/*` 推送常规功能改动。
- `release/*` 只用于发布快照，不作为日常集成分支。
- tag、根版本号和各 workspace 的同步版本必须一致。
- tag 必须指向 `origin/release/*` 中的提交，否则发布工作流会拒绝构建。
