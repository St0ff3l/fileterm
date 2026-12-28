import { useEffect } from 'react'
import type { OrderedTabEntry } from './tab-bar'

export type TabShortcut = 'newTab' | 'numbers' | 'cycle' | 'adjacent' | 'angles'
export type ShortcutChoice = 'default' | 'shift' | 'off'

const storagePrefix = 'fileterm.tab-shortcuts.'

// The settings window and workspace share storage. Read only on matching chords.
export function readTabShortcut(name: TabShortcut): ShortcutChoice {
  try {
    const value = window.localStorage?.getItem(storagePrefix + name)
    if (value === 'off' || (name === 'newTab' && value === 'shift')) return value
  } catch {
    // Storage may be disabled by the WebView.
  }
  return 'default'
}

export function saveTabShortcut(name: TabShortcut, value: ShortcutChoice) {
  if (value === 'default') window.localStorage.removeItem(storagePrefix + name)
  else window.localStorage.setItem(storagePrefix + name, value)
}

function matchesNewTab(event: KeyboardEvent, platform: string | undefined) {
  if (event.altKey || (event.key.toLowerCase() !== 't' && event.code !== 'KeyT')) return false
  if (platform === 'darwin' && event.metaKey && !event.ctrlKey) {
    return readTabShortcut('newTab') === (event.shiftKey ? 'shift' : 'default')
  }
  return (
    (platform === 'win32' || platform === 'linux') &&
    event.ctrlKey &&
    event.shiftKey &&
    !event.metaKey &&
    readTabShortcut('newTab') !== 'off'
  )
}

function targetTabIndex(
  event: KeyboardEvent,
  platform: string | undefined,
  activeIndex: number,
  count: number
): number | null {
  const isMac = platform === 'darwin'
  const { key, code, ctrlKey, metaKey, altKey, shiftKey } = event
  let direction = 0
  let group: TabShortcut = 'adjacent'
  if (ctrlKey && !metaKey && !altKey) {
    if (key === 'Tab') {
      direction = shiftKey ? -1 : 1
      group = 'cycle'
    } else if (!isMac && !shiftKey && key === 'PageDown') direction = 1
    else if (!isMac && !shiftKey && key === 'PageUp') direction = -1
  }
  if (isMac && metaKey && !ctrlKey) {
    if (altKey && !shiftKey) {
      if (key === 'ArrowRight') direction = 1
      else if (key === 'ArrowLeft') direction = -1
    } else if (!altKey) {
      group = 'angles'
      if (key === '<' || (shiftKey && code === 'Comma')) direction = -1
      else if (key === '>' || (shiftKey && code === 'Period')) direction = 1
    }
  }
  if (direction && readTabShortcut(group) !== 'off') {
    return activeIndex < 0 ? (direction > 0 ? 0 : count - 1) : (activeIndex + direction + count) % count
  }

  const matchesNumberModifier =
    platform === 'win32'
      ? altKey && !ctrlKey && !metaKey
      : !altKey && (isMac ? metaKey && !ctrlKey : ctrlKey && !metaKey)
  if (matchesNumberModifier && !shiftKey && /^[1-9]$/.test(key) && readTabShortcut('numbers') !== 'off') {
    return key === '9' ? count - 1 : Number(key) - 1
  }
  return null
}

export function useWorkspaceTabShortcuts({
  tabs,
  activeKey,
  onAddTab,
  onActivateHome,
  onActivateSession
}: {
  tabs: readonly OrderedTabEntry[]
  activeKey: string | null
  onAddTab(): void
  onActivateHome(id: string): void
  onActivateSession(id: string): void
}) {
  useEffect(() => {
    const platform = window.fileterm?.platform
    let activeIndex = tabs.findIndex((entry) => entry.key === activeKey)
    const onKeyDown = (event: KeyboardEvent) => {
      if (
        event.defaultPrevented ||
        event.isComposing ||
        (!event.ctrlKey && !event.metaKey && !event.altKey) ||
        document.querySelector('[aria-modal="true"], .modal-backdrop') ||
        document.querySelector('[data-remote-shortcut-capture="true"] canvas:focus')
      ) {
        return
      }
      if (matchesNewTab(event, platform)) {
        event.preventDefault()
        event.stopPropagation()
        if (!event.repeat) onAddTab()
        return
      }
      if (!tabs.length) return
      const index = targetTabIndex(event, platform, activeIndex, tabs.length)
      if (index === null) return

      // Capture before xterm so tab navigation never reaches the remote shell.
      event.preventDefault()
      event.stopPropagation()
      const entry = tabs[index]
      if (!entry || index === activeIndex) return
      activeIndex = index
      if (entry.kind === 'local') onActivateHome(entry.id)
      else onActivateSession(entry.tab.id)
    }
    window.addEventListener('keydown', onKeyDown, true)
    return () => window.removeEventListener('keydown', onKeyDown, true)
  }, [tabs, activeKey, onAddTab, onActivateHome, onActivateSession])
}
