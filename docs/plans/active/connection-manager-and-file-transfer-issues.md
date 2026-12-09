# Connection manager and file transfer fixes

Refs #436, #437, #438, #439, #443, #451.

- #436: Keep the existing remote text editor size limit. Size the root exec capture for Base64 and PTY line endings, reject truncated output before decoding, and use the configured file operation timeout. Reject oversized files before emitting Base64. Exercise the actual SSH channel and PTY reader with 1 KiB, 300 KiB and an oversized file, using a local server that emulates su authentication.
- #437: Retain the existing Xlight FTP upload fix. Handle optional FEAT replies of 500 or 502 and the standard single-line 211 after a successful transfer and retain size verification and checksums where advertised. Preserve the operation and server reply in upload errors. The original Windows report gives no FTP server or error details, so its exact failure remains unconfirmed.
- #438: Open an editable draft from a connection's context menu and create a new profile when saved. Keep the form open and attach it to the saved profile so subsequent saves update the copy. Preserve connection settings and references to saved keys, proxies and tunnels. Inherit the saved login password in Rust unless explicitly replaced or cleared. Reset host fingerprints and other inline secrets when seeding the draft.
- #439: Put name, host and manual order in the name column header menu. Sort within each folder and remember the chosen view locally. Manual mode restores the saved drag order.

The proxy and tunnel, command, SSH key and background session lists share the name header sort menu. Each list stores its own preference. Command and key lists retain a manual mode and keep grouped items inside their existing folders.
Type sorting includes folder rows and distinguishes SSH and HTTP tunnels from SOCKS5 and HTTP CONNECT proxies.
The proxy and tunnel list also stores a shared manual drag order across protocols. Dragging in a filter changes only the visible items’ positions.
The server overview cards and list follow the connection manager’s sort and saved row order. A temporary list column sort is cleared when the shared order changes.

- #443: 文件面板的「下载到当前本地文件夹」直接使用左侧当前目录，保留同名本地文件。「下载...」打开系统目录选择器；取消时不建立传输任务。浏览器继续使用浏览器下载。
- #451: 远程文件的「预览 / 编辑」复用内置文本编辑器，读取远端内容并保存回原路径。桌面文件工具栏的下载先选择目录；当前本地目录仅在本地面板可见时作为右键快捷下载目标。两种菜单下载均跳过同名文件。文件面板拦截非编辑区的 WebView 默认右键菜单，保留应用的文件菜单与文本框编辑菜单。
