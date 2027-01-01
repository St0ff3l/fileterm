import type { TerminalCommandHistoryEntry } from '@fileterm/core'

type HistoryApi = {
  getTerminalCommandHistory(profileId: string): Promise<TerminalCommandHistoryEntry[]>
  compareAndSetTerminalCommandHistory(
    profileId: string,
    expected: TerminalCommandHistoryEntry[],
    entries: TerminalCommandHistoryEntry[]
  ): Promise<boolean>
}

export class CommandHistoryWriter {
  private pending: Promise<void> = Promise.resolve()

  save(
    api: HistoryApi,
    profileId: string,
    expected: TerminalCommandHistoryEntry[],
    next: TerminalCommandHistoryEntry[]
  ) {
    const result = this.pending.then(async () => {
      if (await api.compareAndSetTerminalCommandHistory(profileId, expected, next)) {
        return { saved: true, current: next }
      }
      return { saved: false, current: await api.getTerminalCommandHistory(profileId) }
    })
    this.pending = result.then(
      () => undefined,
      () => undefined
    )
    return result
  }
}
