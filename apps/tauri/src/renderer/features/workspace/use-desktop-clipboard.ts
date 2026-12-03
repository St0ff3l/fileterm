import { useEffect, useRef, useState, type RefObject } from 'react'
import type { DesktopClipboardState, DesktopInput } from '@fileterm/core'
import {
  downloadDesktopClipboardFile,
  getDesktopClipboardState,
  pickAndSendDesktopClipboardFiles,
  readDesktopClipboard,
  sendDesktopClipboardFiles
} from '../../../bridge/tauri-api'
import { t } from '../../i18n'
import { APP_EVENT, onAppEvent } from '../../lib/app-events'
import type { RemoteDesktopToolbarAction } from './remote-desktop-toolbar'

type UseDesktopClipboardParams = {
  tabId: string
  isRdp: boolean
  active: boolean
  ready: boolean
  connected: boolean
  readOnly: boolean
  syncClipboard: boolean
  generation: RefObject<number>
  canvas: RefObject<HTMLCanvasElement | null>
  send: (input: DesktopInput, release?: boolean, continuous?: boolean) => boolean
  action: (run: () => Promise<void>, actionKey: RemoteDesktopToolbarAction) => Promise<void>
  onToast: (message: string) => void
}

export function useDesktopClipboard({
  tabId,
  isRdp,
  active,
  ready,
  connected,
  readOnly,
  syncClipboard,
  generation,
  canvas,
  send,
  action,
  onToast
}: UseDesktopClipboardParams) {
  const [clipboardState, setClipboardState] = useState<DesktopClipboardState | null>(null)
  const lastRemoteVersion = useRef(0)
  const lastLocalText = useRef('')

  useEffect(() => {
    if (!connected || !ready) {
      setClipboardState(null)
      lastRemoteVersion.current = 0
      return
    }
    let cancelled = false
    const syncOnce = async () => {
      const gen = generation.current
      if (!gen) return
      try {
        const next = await getDesktopClipboardState(tabId, gen)
        if (cancelled) return
        setClipboardState(next)
        if (syncClipboard && next.version !== lastRemoteVersion.current) {
          lastRemoteVersion.current = next.version
          if (next.text && next.text !== lastLocalText.current) {
            lastLocalText.current = next.text
            await window.fileterm?.writeClipboardText(next.text).catch(() => undefined)
          }
        }
      } catch {
        // Ignore transient disconnect races while polling clipboard state.
      }
    }
    void syncOnce()
    if (!active) return
    const timer = window.setInterval(() => void syncOnce(), 1500)
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [active, connected, ready, syncClipboard, tabId, generation])

  useEffect(() => {
    if (!active || !connected || !ready || !syncClipboard || readOnly) return
    const pushIfChanged = async () => {
      const text = await window.fileterm?.readClipboardText().catch(() => '')
      if (!text || text === lastLocalText.current) return
      if (new TextEncoder().encode(text).length > 16 * 1024) return
      lastLocalText.current = text
      send({ kind: 'clipboard', text })
    }
    void pushIfChanged()
    window.addEventListener('focus', pushIfChanged)
    return () => window.removeEventListener('focus', pushIfChanged)
  }, [active, connected, ready, syncClipboard, readOnly, send])

  useEffect(() => {
    if (!isRdp || !active || !connected || !ready || readOnly) return
    return onAppEvent(APP_EVENT.tauriNativeDrop, (detail) => {
      const element = canvas.current
      if (!element || !detail.paths.length) return
      const ratio = window.devicePixelRatio || 1
      const hit = document.elementFromPoint(detail.position.x / ratio, detail.position.y / ratio)
      if (hit !== element && !element.contains(hit)) return
      detail.consume()
      void action(async () => {
        const count = await sendDesktopClipboardFiles(tabId, generation.current, detail.paths)
        if (count > 0) {
          setClipboardState(await getDesktopClipboardState(tabId, generation.current))
          onToast(t.desktopClipboardFilesReady.replace('{count}', String(count)))
        }
      }, 'clipboard-files')
    })
  }, [isRdp, active, connected, ready, readOnly, tabId, generation, canvas, action, onToast])

  return {
    clipboardState,
    pushClipboard() {
      void action(async () => {
        const text = await window.fileterm?.readClipboardText()
        if (!text) return
        if (new TextEncoder().encode(text).length > 16 * 1024) throw new Error(t.desktopClipboardTooLarge)
        lastLocalText.current = text
        send({ kind: 'clipboard', text })
      }, 'clipboard-push')
    },
    receiveClipboard() {
      void action(async () => {
        const text = await readDesktopClipboard(tabId, generation.current)
        if (text === null) throw new Error(t.desktopClipboardUnavailable)
        lastLocalText.current = text
        await window.fileterm?.writeClipboardText(text)
      }, 'clipboard-receive')
    },
    pickAndSendFiles() {
      void action(async () => {
        const count = await pickAndSendDesktopClipboardFiles(tabId, generation.current)
        if (count > 0) {
          setClipboardState(await getDesktopClipboardState(tabId, generation.current))
        }
      }, 'clipboard-files')
    },
    downloadFile(index: number) {
      void action(async () => {
        await downloadDesktopClipboardFile(tabId, generation.current, index)
      }, 'clipboard-download')
    }
  }
}
