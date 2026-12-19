import type { TerminalDataPayload } from '@fileterm/core'

export type TerminalOutputDelivery = TerminalDataPayload & { deliveryId?: number; skippedBytesBefore?: number }
export type TerminalOutputListener = (payload: TerminalDataPayload) => void | Promise<void>

let readProgress: () => object | null = () => null

interface DesktopAckIpc {
  transformCallback(callback: () => void, once: boolean): number
  unregisterCallback(id: number): void
  ipc(request: {
    cmd: string
    callback: number
    error: number
    payload: { channelId: number; deliveryId: number }
  }): void
}

// Tauri invoke owns two callbacks until a reply arrives. Racing it against
// a timer would leave both registered on every lost reply. The subscription
// has already established IPC before any delivery can reach this path.
export function acknowledgeDesktopOutput(channelId: number, deliveryId: number): Promise<void> {
  const transport = (window as unknown as { __TAURI_INTERNALS__: DesktopAckIpc }).__TAURI_INTERNALS__
  return new Promise<void>((resolve, reject) => {
    const finish = (success: boolean) => {
      clearTimeout(timer)
      transport.unregisterCallback(callback)
      transport.unregisterCallback(error)
      if (success) resolve()
      else reject(new Error('Terminal ACK failed or timed out'))
    }
    const callback = transport.transformCallback(() => finish(true), true)
    const error = transport.transformCallback(() => finish(false), true)
    const timer = setTimeout(() => finish(false), 5000)
    try {
      transport.ipc({ cmd: 'app_ack_terminal_data', callback, error, payload: { channelId, deliveryId } })
    } catch {
      finish(false)
    }
  })
}

/** Snapshot of the current window subscription; no terminal contents are retained. */
export function getTerminalOutputProgress(): object | null {
  return readProgress()
}

/** Release native credit only after every matching terminal finishes parsing. */
export function createTerminalOutputDelivery(
  listeners: Set<TerminalOutputListener>,
  acknowledge: (deliveryId: number) => Promise<void>,
  diagnostic: (message: string) => void,
  isNativeChannelCurrent?: () => boolean
) {
  let pendingCharacters = 0
  let pendingBatches = 0
  let lastReport = -Infinity
  let busySince = 0
  let lastParsedAt: number | undefined
  const pendingAcks = new Map<number, number>()
  let lastAckElapsedMs: number | undefined
  let maxAckElapsedMs = 0
  const progress = {
    receivedBatches: 0,
    parsedBatches: 0,
    acknowledgedBatches: 0,
    untrackedBatches: 0,
    parseFailures: 0,
    ackFailures: 0,
    ackRetries: 0,
    lastReceivedDeliveryId: undefined as number | undefined,
    lastParsedDeliveryId: undefined as number | undefined,
    lastSuccessfulDeliveryId: undefined as number | undefined,
    lastAcknowledgedDeliveryId: undefined as number | undefined
  }
  const snapshot = () => ({
    ...progress,
    pendingCharacters,
    pendingBatches,
    pendingAcknowledgements:
      progress.parsedBatches - progress.acknowledgedBatches - progress.ackFailures - progress.untrackedBatches,
    busyForMs: pendingBatches ? Math.round(performance.now() - busySince) : 0,
    sinceLastParsedMs: lastParsedAt === undefined ? undefined : Math.round(performance.now() - lastParsedAt),
    trackedPendingAcks: pendingAcks.size,
    oldestTrackedAckAgeMs: pendingAcks.size
      ? Math.round(performance.now() - Math.min(...pendingAcks.values()))
      : undefined,
    lastAckElapsedMs,
    maxAckElapsedMs
  })
  async function acknowledgeParsed(deliveryId: number) {
    const ackStarted = performance.now()
    if (pendingAcks.size < 64) pendingAcks.set(deliveryId, ackStarted)
    let delay = 250
    try {
      for (;;) {
        try {
          await acknowledge(deliveryId)
          progress.acknowledgedBatches++
          progress.lastAcknowledgedDeliveryId = deliveryId
          return
        } catch {
          // Rust removes each permit once. Retry only the ID, never the parsed output.
          if (!isNativeChannelCurrent?.() || !pendingAcks.has(deliveryId)) break
          await new Promise((resolve) => setTimeout(resolve, delay))
          if (!isNativeChannelCurrent()) break
          progress.ackRetries++
          delay = Math.min(delay * 2, 5000)
        }
      }
      progress.ackFailures++
    } finally {
      pendingAcks.delete(deliveryId)
      lastAckElapsedMs = Math.round(performance.now() - ackStarted)
      maxAckElapsedMs = Math.max(maxAckElapsedMs, lastAckElapsedMs)
    }
  }
  readProgress = snapshot
  return (payload: TerminalOutputDelivery) => {
    if (payload.skippedBytesBefore) {
      payload = {
        ...payload,
        chunk: `\x18\x1b[0m\r\n[FileTerm: window display skipped ${payload.skippedBytesBefore} bytes while busy; press Ctrl+L to redraw]\r\n${payload.chunk}`
      }
    }
    const started = performance.now()
    if (!pendingBatches) busySince = started
    progress.receivedBatches++
    progress.lastReceivedDeliveryId = payload.deliveryId
    pendingCharacters += payload.chunk.length
    pendingBatches++
    void Promise.allSettled([...listeners].map((listener) => Promise.resolve().then(() => listener(payload))))
      .then((results) => {
        const elapsedMs = performance.now() - started
        const failed = results.some((result) => result.status === 'rejected')
        const now = performance.now()
        lastParsedAt = now
        progress.parsedBatches++
        progress.lastParsedDeliveryId = payload.deliveryId
        if (failed) progress.parseFailures++
        else progress.lastSuccessfulDeliveryId = payload.deliveryId
        if ((failed || payload.skippedBytesBefore || elapsedMs >= 1000) && now - lastReport >= 30000) {
          lastReport = now
          diagnostic(
            JSON.stringify({
              event: 'terminal-output-parse',
              progress: snapshot(),
              elapsedMs: Math.round(elapsedMs),
              deliveryId: payload.deliveryId,
              batchCharacters: payload.chunk.length,
              pendingCharacters,
              pendingBatches,
              listenerCount: listeners.size,
              failed,
              skippedBytesBefore: payload.skippedBytesBefore
            })
          )
        }
      })
      .finally(() => {
        pendingCharacters -= payload.chunk.length
        pendingBatches--
        const deliveryId = payload.deliveryId
        if (deliveryId === undefined) {
          // Legacy deliveries have no native credit to acknowledge.
          progress.untrackedBatches++
          return
        }
        return acknowledgeParsed(deliveryId)
      })
      .catch(() => undefined)
  }
}
