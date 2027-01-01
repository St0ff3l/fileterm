# 双端预览缺口

第 59 批在本机 Chromium 加载左右对比页，四种外观各 477 张对比卡，两侧均能解码。控件合集使用代理表单，AI 输入区按预览脚本使用匹配的对话截图。下表记录两侧原图宽高比相差超过 2% 的候选项，便于定位视口、裁切与实际布局差异。该阈值只用于筛查，不能证明界面是否一致。GPUI 为 125% 原图。

| 入口                                                                                                              | Tauri 像素 | GPUI 像素  | 涉及外观             |
| ----------------------------------------------------------------------------------------------------------------- | ---------- | ---------- | -------------------- |
| [batch-command](../region-previews/index.html?client=compare&q=batch-command)                                     | 400 × 150  | 525 × 204  | 全部                 |
| [batch-history](../region-previews/index.html?client=compare&q=batch-history)                                     | 520 × 226  | 800 × 279  | 全部                 |
| [bookmarks](../region-previews/index.html?client=compare&q=bookmarks)                                             | 600 × 302  | 750 × 302  | 全部                 |
| [bookmarks-saved](../region-previews/index.html?client=compare&q=bookmarks-saved)                                 | 600 × 302  | 750 × 302  | 全部                 |
| [call-detail](../region-previews/index.html?client=compare&q=call-detail)                                         | 620 × 662  | 775 × 624  | 全部                 |
| [close-confirm](../region-previews/index.html?client=compare&q=close-confirm)                                     | 540 × 158  | 675 × 191  | 全部                 |
| [close-confirm-danger-hover](../region-previews/index.html?client=compare&q=close-confirm-danger-hover)           | 540 × 158  | 675 × 191  | 全部                 |
| [close-confirm-hover](../region-previews/index.html?client=compare&q=close-confirm-hover)                         | 540 × 158  | 675 × 191  | 全部                 |
| [command-editor](../region-previews/index.html?client=compare&q=command-editor)                                   | 660 × 502  | 1075 × 850 | dark、dark-classic   |
| [command-editor](../region-previews/index.html?client=compare&q=command-editor)                                   | 660 × 506  | 1075 × 850 | light、light-classic |
| [connection-editor](../region-previews/index.html?client=compare&q=connection-editor)                             | 900 × 852  | 1075 × 850 | 全部                 |
| [connection-network](../region-previews/index.html?client=compare&q=connection-network)                           | 900 × 688  | 1125 × 840 | light、light-classic |
| [copilot-delete-current](../region-previews/index.html?client=compare&q=copilot-delete-current)                   | 368 × 780  | 460 × 1025 | 全部                 |
| [copilot-history-empty](../region-previews/index.html?client=compare&q=copilot-history-empty)                     | 368 × 780  | 460 × 1025 | 全部                 |
| [delete-confirm](../region-previews/index.html?client=compare&q=delete-confirm)                                   | 540 × 158  | 675 × 191  | 全部                 |
| [error-dialog](../region-previews/index.html?client=compare&q=error-dialog)                                       | 440 × 176  | 550 × 200  | 全部                 |
| [file-conflict](../region-previews/index.html?client=compare&q=file-conflict)                                     | 540 × 272  | 675 × 317  | 全部                 |
| [network-toolbar](../region-previews/index.html?client=compare&q=network-toolbar)                                 | 1064 × 36  | 1240 × 45  | 全部                 |
| [network-toolbar-hover](../region-previews/index.html?client=compare&q=network-toolbar-hover)                     | 1064 × 36  | 1240 × 45  | 全部                 |
| [new-file](../region-previews/index.html?client=compare&q=new-file)                                               | 440 × 194  | 550 × 235  | 全部                 |
| [portable-update](../region-previews/index.html?client=compare&q=portable-update)                                 | 540 × 182  | 675 × 250  | 全部                 |
| [proxy-profile](../region-previews/index.html?client=compare&q=proxy-profile)                                     | 900 × 680  | 1075 × 850 | dark、dark-classic   |
| [rename-file](../region-previews/index.html?client=compare&q=rename-file)                                         | 440 × 194  | 550 × 235  | 全部                 |
| [session-tunnel-delete-failure](../region-previews/index.html?client=compare&q=session-tunnel-delete-failure)     | 540 × 246  | 675 × 301  | 全部                 |
| [settings-security-remove](../region-previews/index.html?client=compare&q=settings-security-remove)               | 540 × 254  | 675 × 309  | 全部                 |
| [settings-security-remove-busy](../region-previews/index.html?client=compare&q=settings-security-remove-busy)     | 540 × 254  | 675 × 309  | 全部                 |
| [settings-security-remove-failed](../region-previews/index.html?client=compare&q=settings-security-remove-failed) | 540 × 322  | 675 × 377  | 全部                 |
| [settings-security-reset-failed](../region-previews/index.html?client=compare&q=settings-security-reset-failed)   | 540 × 246  | 675 × 298  | 全部                 |
| [smb-credentials](../region-previews/index.html?client=compare&q=smb-credentials)                                 | 500 × 406  | 625 × 473  | 全部                 |
| [tunnel-profile](../region-previews/index.html?client=compare&q=tunnel-profile)                                   | 900 × 680  | 1075 × 850 | dark、dark-classic   |

## 9.03 原生菜单与键鼠

对照 Tauri src-tauri/src/lib/menu.rs、features/layout/window-menubar.tsx，GPUI chrome/menubar.rs、chrome/menubar/native.rs、session/terminal/zoom.rs。界面缩放锁禁用菜单，终端锁由目标窗格处理，窗口关闭和退出使用不同快捷键。菜单重新加载与跨窗设置事件统一在 main.rs 的 replace_preferences 重排探测周期。八项菜单测试与四项缩放测试覆盖子窗口、关闭工具栏、语言、锁定、重载、分屏滚轮与手势。原生系统窗口命中、混合缩放与三端物理输入待验。

第 60 批新增 WebDAV 冲突预览，另行解码，不计入第 59 批的候选表。

## 第 72 批 · 索引复核

Chrome 左右对比模式四套外观各 490 个唯一入口，逐卡核对两张图片并等待解码，3920 次解码均成功，含合集代理图。按两图宽高比之比偏离 1 超过 2% 筛选，深色两套各 37 个，浅色两套各 35 个。相对第 59 批表格，新增候选如下，统一留到视觉验收。

- [流式三态](../region-previews/index.html?client=compare&q=copilot-stream-)、[参考终端](../region-previews/index.html?client=compare&q=copilot-context-on)、[移除供应商](../region-previews/index.html?client=compare&q=copilot-orphan)沿用历史预览的两种视口，368 × 780 与 460 × 1025。验收时先统一可用高度。
- [工具审批三态](../region-previews/index.html?client=compare&q=copilot-review-)为 340 × 183 与 425 × 289，需核对内容换行和容器高度。
- 控件合集的代理图仅用于导航，不能代表实际控件。

## 第 75 批 · 索引复核

Chrome 四种外观各 492 组，两侧共 3936 次解码成功。沿用上次筛选条件，深色两套各 37 组、浅色两套各 35 组。重录的 FTPS 表单和新增的远程桌面会话错误均未进入比例差异列表。实际键鼠与平台验收仍待完成。

## 第 119 批 · 服务器列表

[筛选后勾选](../region-previews/index.html?client=compare&q=server-batch-filter-selected)的两端列表列顺序已对齐。Tauri 圆形选择指示与 GPUI 方形变体、名称列排序箭头换行等外观差异留待最终视觉验收；截图分别为 100% 与 125% 输出。
