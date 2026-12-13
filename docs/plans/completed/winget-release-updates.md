# WinGet 正式版更新

- 沿用社区仓库已有的 St0ff3l.FileTerm 清单，在正式版 Release 成功后更新两个 Windows NSIS 安装包。
- 单独生成并核对清单，仅在提交阶段向 WinGet Create 提供专用令牌。缺少令牌时跳过自动提交。
- 用独立工作流验证已发布的版本，按需重试提交。参见[发布清单](../../quality/auto-update-release-checklist.md#winget-更新与重试)。
