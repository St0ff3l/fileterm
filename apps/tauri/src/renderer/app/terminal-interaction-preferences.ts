import type { TerminalInteractionPreferences } from '@fileterm/core'

let current: TerminalInteractionPreferences = {
  scrollbackLines: 6000,
  unlimitedScrollback: false,
  copyOnSelect: false,
  rightClickPaste: false
}

const listeners = new Set<() => void>()

export function getTerminalInteraction() {
  return current
}

export function getTerminalScrollback() {
  return current.unlimitedScrollback ? 0xffffffff : current.scrollbackLines
}

export function setTerminalInteraction(next: TerminalInteractionPreferences | undefined) {
  if (!next) return
  current = next
  listeners.forEach((listener) => listener())
}

export function subscribeTerminalInteraction(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}
