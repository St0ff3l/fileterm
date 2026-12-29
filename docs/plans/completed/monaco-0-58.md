# Monaco Editor 0.58.0

- FileTerm 和根工作区同时锁定 Monaco 0.58.0。npm 11.12.1 在只由子工作区引用 Monaco 时，干净安装仍解析到 DOMPurify 3.4.17。根工作区直接声明 Monaco 后，限定于 Monaco 的 override 生效，复用应用声明的 DOMPurify 3.5.2。
- Monaco 的 ESM 源码还通过相对路径加载内嵌的 DOMPurify。Vite 开发预打包和生产构建都重定向到安装的修复版。下次升级需重新核对两份产物和 npm 审计，待上游两处均修复后移除临时覆盖。
- 编辑器通过 Vite 打包通用、TypeScript、JSON、HTML 和 CSS Worker。浏览器测试使用应用的实际配置，验证中文、换行符、保存、撤销、空白符显示和 TypeScript 诊断。
- 干净安装、生产构建、离线字体和许可检查通过。独立生产模式测试确认通用和 TypeScript Worker 加载本地资源，错误示例产生 TS2322。浏览器测试模拟文件保存边界，未连接远程主机。
