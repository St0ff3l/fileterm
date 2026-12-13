import {
  useRef,
  type Dispatch,
  type KeyboardEvent,
  type PointerEvent,
  type RefObject,
  type SetStateAction
} from 'react'
import type { DesktopInput } from '@fileterm/core'
import { sendDesktopInput } from '../../../bridge/tauri-api'
import { t } from '../../i18n'
import { chunkDesktopText, coalesceDesktopInput, desktopKey, mapRemoteKeyboardEvent } from './desktop-input'
import type { RemoteDesktopToolbarAction } from './remote-desktop-toolbar'
import type { DesktopComboSpec } from './remote-desktop-toolbar-menus'

export type DesktopKeyInput = Extract<DesktopInput, { kind: 'key' }>
export type DesktopResizeFeedback = { previousSize: string; status: 'waiting' | 'unchanged' }

type UseDesktopInputParams = {
  tabId: string
  isRdp: boolean
  active: boolean
  ready: boolean
  connected: boolean
  readOnly: boolean
  captureShortcuts: boolean
  mapCmdToCtrl: boolean
  generation: RefObject<number>
  canvas: RefObject<HTMLCanvasElement | null>
  keys: RefObject<Map<string, DesktopKeyInput>>
  pointer: RefObject<{ x: number; y: number; buttons: number }>
  coordinateBounds: { minX: number; maxX: number } | null
  setError: Dispatch<SetStateAction<string>>
  setResizeFeedback: Dispatch<SetStateAction<DesktopResizeFeedback | null>>
  setExpanded: Dispatch<SetStateAction<boolean>>
  onReleaseShortcutCapture: () => void
  action: (run: () => Promise<void>, actionKey: RemoteDesktopToolbarAction) => Promise<void>
}

export function useDesktopInput({
  tabId,
  isRdp,
  active,
  ready,
  connected,
  readOnly,
  captureShortcuts,
  mapCmdToCtrl,
  generation,
  canvas,
  keys,
  pointer,
  coordinateBounds,
  setError,
  setResizeFeedback,
  setExpanded,
  onReleaseShortcutCapture,
  action
}: UseDesktopInputParams) {
  const queue = useRef<Array<{ generation: number; input: DesktopInput; continuous: boolean }>>([])
  const inputFrame = useRef<number | null>(null)
  const sending = useRef(false)
  const lastRightAltTapAt = useRef(0)
  const capturedPointer = useRef<{ id: number; generation: number } | null>(null)

  function flushInput() {
    if (inputFrame.current !== null) {
      window.cancelAnimationFrame(inputFrame.current)
      inputFrame.current = null
    }
    if (sending.current) return
    const buffered = queue.current
    sending.current = true
    void (async () => {
      try {
        while (buffered.length && inputFrame.current === null) {
          const next = buffered.shift()
          if (!next || next.generation !== generation.current) continue
          try {
            await sendDesktopInput(tabId, next.generation, next.input)
          } catch (error) {
            if (String(error).includes('Remote desktop input busy')) {
              setError(t.desktopInputBusy)
              continue
            }
            throw error
          }
        }
      } catch (error) {
        buffered.length = 0
        setResizeFeedback(null)
        setError(String(error))
      } finally {
        sending.current = false
      }
    })()
  }

  function send(input: DesktopInput, release = false, continuous = false) {
    const id = generation.current
    if (!id || (!release && (!active || readOnly || !connected))) return false
    const buffered = queue.current
    const previous = buffered.at(-1)
    const merged =
      continuous && previous?.continuous && previous.generation === id
        ? coalesceDesktopInput(previous.input, input, isRdp)
        : undefined
    if (merged && previous) {
      previous.input = merged
    } else {
      if (!release && buffered.length >= 64) {
        if (continuous) return false
        const olderMotion = buffered.findIndex((item) => item.continuous)
        if (olderMotion === -1) {
          setError(t.desktopInputBusy)
          return false
        }
        buffered.splice(olderMotion, 1)
      }
      buffered.push({ generation: id, input, continuous })
    }
    if (!continuous) flushInput()
    else if (inputFrame.current === null) {
      inputFrame.current = window.requestAnimationFrame(flushInput)
    }
    return true
  }

  function releasePointer() {
    const captured = capturedPointer.current
    capturedPointer.current = null
    const target = canvas.current
    if (captured && target?.hasPointerCapture(captured.id)) target.releasePointerCapture(captured.id)
    if (pointer.current.buttons) {
      pointer.current.buttons = 0
      send({ kind: 'pointer', ...pointer.current }, true)
    }
  }

  function releaseInput() {
    for (let i = queue.current.length - 1; i >= 0; i--) {
      if (queue.current[i].continuous) queue.current.splice(i, 1)
    }
    for (const item of keys.current.values()) send({ ...item, down: false }, true)
    keys.current.clear()
    releasePointer()
    if (inputFrame.current !== null) flushInput()
  }

  function key(event: KeyboardEvent<HTMLCanvasElement>, down: boolean) {
    if (readOnly || event.nativeEvent.isComposing) return
    if (captureShortcuts) {
      if (down && event.ctrlKey && event.altKey && event.shiftKey) {
        onReleaseShortcutCapture()
        event.preventDefault()
        event.stopPropagation()
        return
      }
      if (down && event.code === 'AltRight' && !event.repeat) {
        const now = performance.now()
        if (now - lastRightAltTapAt.current <= 400) {
          lastRightAltTapAt.current = 0
          onReleaseShortcutCapture()
          event.preventDefault()
          event.stopPropagation()
          return
        }
        lastRightAltTapAt.current = now
      }
    } else if (event.metaKey && ['KeyQ', 'KeyW', 'KeyM'].includes(event.code)) {
      return
    }
    if (event.code === 'Escape' && event.shiftKey) {
      if (down) {
        event.currentTarget.blur()
        setExpanded(false)
        onReleaseShortcutCapture()
      }
      event.preventDefault()
      return
    }
    const mapped = mapRemoteKeyboardEvent(event.code, event.key, mapCmdToCtrl)
    const value = down ? desktopKey(mapped.code, mapped.key, true) : keys.current.get(event.code)
    if (!value || (isRdp ? !value.code : !value.keysym)) return
    event.preventDefault()
    event.stopPropagation()
    if (down) keys.current.set(event.code, value)
    else keys.current.delete(event.code)
    send({ ...value, down }, !down)
  }

  function coords(element: HTMLCanvasElement, clientX: number, clientY: number) {
    const rect = element.getBoundingClientRect()
    const x = Math.floor(((clientX - rect.left) * element.width) / rect.width)
    return {
      x: coordinateBounds
        ? Math.max(coordinateBounds.minX, Math.min(coordinateBounds.maxX, x))
        : Math.max(0, Math.min(element.width - 1, x)),
      y: Math.max(0, Math.min(element.height - 1, Math.floor(((clientY - rect.top) * element.height) / rect.height)))
    }
  }

  function mouse(event: PointerEvent<HTMLCanvasElement>) {
    if (readOnly || !active || !ready || !connected) return
    const { currentTarget: target } = event
    const captured = capturedPointer.current
    const ownsPointer = captured?.generation === generation.current
    if (ownsPointer && captured.id !== event.pointerId) return
    const down = event.type === 'pointerdown'
    if (down) {
      target.focus()
      target.setPointerCapture(event.pointerId)
      capturedPointer.current = { id: event.pointerId, generation: generation.current }
    }
    // A move can carry buttons pressed outside the canvas during a view switch.
    const bits = down || ownsPointer ? event.buttons : 0
    if (!bits) capturedPointer.current = null
    const next = {
      ...coords(target, event.clientX, event.clientY),
      buttons: (bits & 1) | ((bits & 2) << 1) | ((bits & 4) >> 1)
    }
    const previous = pointer.current
    const continuous = event.type === 'pointermove' && previous.buttons === next.buttons
    if (continuous && previous.x === next.x && previous.y === next.y) return
    const releasing = (previous.buttons & ~next.buttons) !== 0
    if (send({ kind: 'pointer', ...next }, releasing, continuous)) pointer.current = next
  }

  function lostPointerCapture(event: PointerEvent<HTMLCanvasElement>) {
    if (capturedPointer.current?.id === event.pointerId) releaseInput()
  }

  function sendCombo(combo: DesktopComboSpec) {
    const events = combo.keys.map((item) => desktopKey(item.code, item.key, true))
    events.forEach((input) => send(input))
    events.reverse().forEach((input) => send({ ...input, down: false }, true))
    canvas.current?.focus()
  }

  function typeClipboard() {
    void action(async () => {
      const clipboardText = await window.fileterm?.readClipboardText()
      if (!clipboardText) return
      for (const chunk of chunkDesktopText(clipboardText, 256)) {
        send({ kind: 'text', text: chunk })
      }
      canvas.current?.focus()
    }, 'clipboard-text')
  }

  return { send, releaseInput, releasePointer, key, coords, mouse, lostPointerCapture, sendCombo, typeClipboard }
}
