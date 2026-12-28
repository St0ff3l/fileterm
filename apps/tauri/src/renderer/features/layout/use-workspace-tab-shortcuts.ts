import { useEffect } from 'react'
import { shortcutAction, shortcutDigit } from '../../app/keyboard-shortcuts'
import type { OrderedTabEntry } from './tab-bar'

export function useWorkspaceTabShortcuts({
  tabs,
  activeKey,
  onAddTab,
  onClose,
  onQuit,
  onActivateHome,
  onActivateSession
}: {
  tabs: readonly OrderedTabEntry[]
  activeKey: string | null
  onAddTab(): void
  onClose(): void
  onQuit(): void
  onActivateHome(id: string): void
  onActivateSession(id: string): void
}) {
  useEffect(() => {
    let activeIndex = tabs.findIndex((entry) => entry.key === activeKey)
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return
      const action = shortcutAction(event)
      const target = event.target as HTMLElement | null
      if (
        !action ||
        target?.closest?.('[data-shortcut]') ||
        document.querySelector('[aria-modal="true"], .modal-backdrop') ||
        document.querySelector('[data-remote-shortcut-capture="true"] canvas:focus')
      )
        return

      if (action === 'newTab' || action === 'quit' || action === 'close') {
        // Let xterm close its own focused split. Other tabs use the window's close request.
        if (action === 'close' && target?.closest?.('.xterm')) return
        const run = action === 'newTab' ? onAddTab : action === 'quit' ? onQuit : onClose
        event.preventDefault()
        event.stopPropagation()
        if (!event.repeat) run()
        return
      }
      if (!tabs.length) return
      let index: number
      if (action === 'numbers') {
        const digit = shortcutDigit(event)
        index = digit === '9' ? tabs.length - 1 : Number(digit) - 1
      } else {
        const forward = action === 'next' || action === 'cycleNext' || action === 'angleNext'
        if (!forward && action !== 'previous' && action !== 'cyclePrevious' && action !== 'anglePrevious') return
        index =
          activeIndex < 0
            ? forward
              ? 0
              : tabs.length - 1
            : (activeIndex + (forward ? 1 : -1) + tabs.length) % tabs.length
      }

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
  }, [tabs, activeKey, onAddTab, onClose, onQuit, onActivateHome, onActivateSession])
}
