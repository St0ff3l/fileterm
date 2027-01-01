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
  const mounted = useRef(true)
  const current = useRef({ active, ready, connected, readOnly })
  current.current = { active, ready, connected, readOnly }

  useEffect(() => {
    if (!connected || !ready) {
      setClipboardState(null)
      lastRemoteVersion.current = 0
      return
    }
    let cancelled = false
    let nextRequest = 0
    let appliedRequest = 0
    const syncOnce = async () => {
      const request = ++nextRequest
      const gen = generation.current
      if (!gen) return
      try {
        const next = await getDesktopClipboardState(tabId, gen)
        if (cancelled || generation.current !== gen || request < appliedRequest) return
        appliedRequest = request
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
    if (!active)
      return () => {
        cancelled = true
      }
    const timer = window.setInterval(() => void syncOnce(), 1500)
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [active, connected, ready, syncClipboard, tabId, generation])

  useEffect(() => {
    if (!active || !connected || !ready || !syncClipboard || readOnly) return
    let cancelled = false
    const pushIfChanged = async () => {
      const gen = generation.current
      if (!gen) return
      const text = await window.fileterm?.readClipboardText().catch(() => '')
      if (cancelled || generation.current !== gen || !text || text === lastLocalText.current) return
      if (new TextEncoder().encode(text).length > 16 * 1024) return
      lastLocalText.current = text
      send({ kind: 'clipboard', text })
    }
    void pushIfChanged()
    window.addEventListener('focus', pushIfChanged)
    return () => {
      cancelled = true
      window.removeEventListener('focus', pushIfChanged)
    }
  }, [active, connected, ready, syncClipboard, readOnly, send, generation])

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

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])

  return {
    clipboardState,
    pushClipboard() {
      const gen = generation.current
      void action(async () => {
        if (!gen || !mounted.current) return
        const text = await window.fileterm?.readClipboardText()
        const state = current.current
        if (
          !mounted.current ||
          generation.current !== gen ||
          !state.active ||
          !state.ready ||
          !state.connected ||
          state.readOnly ||
          !text
        )
          return
        if (new TextEncoder().encode(text).length > 16 * 1024) throw new Error(t.desktopClipboardTooLarge)
        lastLocalText.current = text
        send({ kind: 'clipboard', text })
      }, 'clipboard-push')
    },
    receiveClipboard() {
      const gen = generation.current
      void action(async () => {
        if (!gen || !mounted.current) return
        const text = await readDesktopClipboard(tabId, gen)
        const state = current.current
        if (!mounted.current || generation.current !== gen || !state.active || !state.ready || !state.connected) return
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
