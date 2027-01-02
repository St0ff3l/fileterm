import type { FileTermDesktopApi } from '@fileterm/core'

const pendingWrites = new WeakMap<FileTermDesktopApi, Promise<void>>()
const KEY = 'main.tab-ui'

export async function readWorkspaceTabUiState(api: FileTermDesktopApi) {
  await pendingWrites.get(api)?.catch(() => undefined)
  return api.getUiStateItem(KEY)
}

export function writeWorkspaceTabUiState(api: FileTermDesktopApi, value: string) {
  const previous = pendingWrites.get(api) ?? Promise.resolve()
  const write = previous.catch(() => undefined).then(() => api.setUiStateItem(KEY, value))
  pendingWrites.set(api, write)
  const cleanup = () => {
    if (pendingWrites.get(api) === write) pendingWrites.delete(api)
  }
  void write.then(cleanup, cleanup)
  return write
}
