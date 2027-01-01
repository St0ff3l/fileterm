# 概览内容设置：开关与排序并发

默认工作区中的[概览内容](../../../apps/tauri/src/renderer/features/settings/settings-modal/panels/overview-content-settings-section.tsx)有四个显示开关和拖拽排序；[GPUI 对应入口](../../../apps/gpui/src/settings/preferences.rs)使用同一份偏好，模式切换到多服务器时隐藏该区域。共享服务按字段合并偏好，排序本身是一个完整数组。

Tauri/Web [控制器](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/overview.ts)此前在保存完成时覆盖全部概览字段，失败时无条件回滚，可能擦掉其他窗口较新的开关或排序显示。现在保存期间拦截重复提交；收到事件后读取最新持久化值，排除旧事件和乱序读取；迟到回执与失败回滚不覆盖较新事件。读取失败提示并保留最后已知值，后续事件读取成功可恢复。[设置页通用事件处理](../../../apps/tauri/src/renderer/features/settings/settings-modal/controller/effects.ts)不再用事件中的旧快照覆盖这五个字段。

[Chromium 夹具](../../../apps/tauri/tests/browser/overview-preferences-concurrency.mjs)挂载真实设置状态、事件处理、控制器和控件，覆盖外部开关更新、迟到成功与失败、重复提交、旧事件与旧读取、读取失败恢复、真实拖拽排序、保存失败回滚及重试。GPUI 本轮仅核对源码；真实多窗口、GPUI 原生窗口与双端截图待验证。

应用外壳的[偏好事件与快照保存](../../../apps/tauri/src/renderer/hooks/use-workspace-ipc-sync.ts)仍直接使用事件快照，并可能在其他字段变化时写回整份本地快照；这里尚未修复，需独立复现并追踪，不能以设置页的测试代替。两个窗口同时提交不同排序也仍按共享服务现有的整数组写入策略处理，尚未验证冲突提示。
