import { shortcutLabel } from '../app/keyboard-shortcuts'
import { ContextMenu, type ContextMenuEntry } from '../features/common/context-menu'
import { t } from '../i18n'
import type { SplitPaneDirection } from './terminal-view-utils'

type TerminalContextMenuProps = {
  position: { x: number; y: number }
  selectedText: string
  hasSelection: boolean
  hasSplitPane: boolean
  hasCloseablePane: boolean
  setContextMenu(position: { x: number; y: number } | null): void
  runCopy(): void
  runPaste(): Promise<void>
  runPasteSelection(selectedText: string): void
  runFind(): void
  runSaveSessionLog(): Promise<void>
  runClear(): void
  runSplitPane(direction: SplitPaneDirection): void
  runClosePane(): void
}

export function TerminalContextMenu({
  position,
  selectedText,
  hasSelection,
  hasSplitPane,
  hasCloseablePane,
  setContextMenu,
  runCopy,
  runPaste,
  runPasteSelection,
  runFind,
  runSaveSessionLog,
  runClear,
  runSplitPane,
  runClosePane
}: TerminalContextMenuProps) {
  const items: ContextMenuEntry[] = [
    { label: t.copy, shortcut: shortcutLabel('copy'), disabled: !hasSelection, action: runCopy },
    { label: t.paste, shortcut: shortcutLabel('paste'), action: () => void runPaste() },
    {
      label: t.pasteSelectedText,
      disabled: !selectedText,
      action: () => runPasteSelection(selectedText)
    },
    ...(hasSplitPane
      ? [
          { separator: true },
          {
            label: t.splitVertically,
            shortcut: shortcutLabel('splitVertical'),
            action: () => runSplitPane('row')
          },
          {
            label: t.splitHorizontally,
            shortcut: shortcutLabel('splitHorizontal'),
            action: () => runSplitPane('column')
          },
          // 单 pane 的关闭走标签页确认流程。
          ...(hasCloseablePane
            ? [
                {
                  label: t.closePane,
                  shortcut: shortcutLabel('close'),
                  action: runClosePane
                }
              ]
            : [])
        ]
      : []),
    { separator: true },
    { label: t.find, shortcut: shortcutLabel('find'), action: runFind },
    { separator: true },
    { label: t.saveSessionLog, action: () => void runSaveSessionLog() },
    { label: t.clearScreen, action: runClear }
  ]

  return (
    <ContextMenu
      autoFocus={false}
      className="terminal-context-menu"
      items={items}
      onClose={() => setContextMenu(null)}
      position={position}
    />
  )
}
