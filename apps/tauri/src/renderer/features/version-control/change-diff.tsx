import { useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from 'react'
import type { editor } from 'monaco-editor'
import { getConfiguredMonoFontFamily, observeCanvasTextMetrics } from '../../app/font-metrics'
import { readThemeTokenColor } from '../../app/theme-token-color'
import { t } from '../../i18n'
import './change-diff.css'

type Monaco = typeof import('monaco-editor')
type ChangeDiffProps = {
  path: string
  original: string
  modified: string
  split: boolean
  wrap: boolean
  isActive: boolean
  onStats?(added: number, removed: number): void
}

const themeName = 'fileterm-change-diff'
let nextComparisonId = 0

function contentLineCount(model: editor.ITextModel) {
  // Monaco includes an empty cursor line after the final newline.
  const last = model.getLineCount()
  return model.getLineLength(last) === 0 ? last - 1 : last
}

function applyTheme(monaco: Monaco) {
  const root = document.documentElement
  const tokens = getComputedStyle(root)
  const colors: Record<string, string> = {}
  const mapping = {
    'editor.background': '--monaco-editor-bg',
    'editor.foreground': '--monaco-editor-foreground',
    'editorGutter.background': '--monaco-editor-bg',
    'editorLineNumber.foreground': '--monaco-line-number',
    'editorLineNumber.activeForeground': '--monaco-line-number-active',
    'editor.selectionBackground': '--monaco-selection',
    'editor.inactiveSelectionBackground': '--monaco-inactive-selection',
    'diffEditor.border': '--border-subtle',
    'diffEditor.diagonalFill': '--border-subtle'
  }
  for (const [name, token] of Object.entries(mapping)) {
    const color = readThemeTokenColor(tokens, token, '')
    if (color) colors[name] = color
  }
  for (const [kind, token] of [
    ['inserted', '--status-success'],
    ['removed', '--status-danger']
  ]) {
    const color = readThemeTokenColor(tokens, token, '')
    if (!/^#[\da-f]{6}$/i.test(color)) continue
    colors[`diffEditor.${kind}LineBackground`] = color + '19'
    colors[`diffEditor.${kind}TextBackground`] = color + '38'
  }
  monaco.editor.defineTheme(themeName, {
    base: root.dataset.theme?.endsWith('light') || tokens.colorScheme === 'light' ? 'vs' : 'vs-dark',
    inherit: true,
    rules: [],
    colors
  })
  monaco.editor.setTheme(themeName)
}

export function ChangeDiff({ path, original, modified, split, wrap, isActive, onStats }: ChangeDiffProps) {
  const container = useRef<HTMLDivElement>(null)
  const instance = useRef<editor.IStandaloneDiffEditor | null>(null)
  const [monaco, setMonaco] = useState<Monaco>()
  const [error, setError] = useState('')
  const reportStats = useEffectEvent((added: number, removed: number) => onStats?.(added, removed))

  useEffect(() => {
    if (!isActive || monaco) return
    let cancelled = false
    // Load the same bundled workers as the file editor. No CDN loader or remote scripts.
    void Promise.all([import('../files/file-editor-workers'), import('monaco-editor')]).then(
      ([, module]) => {
        if (!cancelled) setMonaco(module)
      },
      (reason: unknown) => {
        if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason))
      }
    )
    return () => {
      cancelled = true
    }
  }, [isActive, monaco])

  useLayoutEffect(() => {
    if (!monaco || !container.current) return
    const diff = monaco.editor.createDiffEditor(container.current, {
      automaticLayout: true,
      readOnly: true,
      domReadOnly: true,
      originalEditable: false,
      contextmenu: false,
      links: false,
      hover: { enabled: 'off' },
      dragAndDrop: false,
      dropIntoEditor: { enabled: false },
      codeLens: false,
      colorDecorators: false,
      occurrencesHighlight: 'off',
      renderValidationDecorations: 'off',
      renderMarginRevertIcon: false,
      renderGutterMenu: false,
      renderOverviewRuler: false,
      overviewRulerLanes: 0,
      minimap: { enabled: false },
      stickyScroll: { enabled: false },
      renderLineHighlight: 'none',
      fontFamily: getConfiguredMonoFontFamily(),
      fontSize: 13,
      lineHeight: 20,
      lineNumbers: 'on',
      lineNumbersMinChars: 4,
      lineDecorationsWidth: 18,
      glyphMargin: false,
      padding: { top: 12, bottom: 12 },
      diffAlgorithm: 'advanced',
      scrollBeyondLastLine: false,
      scrollbar: { useShadows: false, horizontalScrollbarSize: 8, verticalScrollbarSize: 8 },
      ignoreTrimWhitespace: false,
      useInlineViewWhenSpaceIsLimited: false
    })
    instance.current = diff
    const stopMetrics = observeCanvasTextMetrics((fontFamily) => {
      diff.updateOptions({ fontFamily })
      monaco.editor.remeasureFonts()
      diff.layout()
    })
    return () => {
      stopMetrics()
      instance.current = null
      diff.setModel(null)
      diff.dispose()
    }
  }, [monaco])

  useLayoutEffect(() => {
    const diff = instance.current
    if (!monaco || !diff) return
    // Retain the filename for language detection. Identical paths on different
    // hosts, tabs and sides must never share a model or point at a real file.
    const id = ++nextComparisonId
    const filename = path.split(/[\\/]/).at(-1) || 'text'
    const model = (side: string, text: string) =>
      monaco.editor.createModel(
        text,
        /\.(vue|svelte|astro)$/i.test(filename) ? 'html' : undefined,
        monaco.Uri.from({ scheme: 'inmemory', path: `/fileterm-diff/${id}/${side}/${filename}` })
      )
    const before = model('original', original)
    const after = model('modified', modified)
    const beforeLines = contentLineCount(before)
    const afterLines = contentLineCount(after)
    const subscription = diff.onDidUpdateDiff(() => {
      if (diff.getModel()?.modified !== after) return
      const changes = diff.getLineChanges()
      if (!changes) return
      let added = 0
      let removed = 0
      for (const change of changes) {
        if (change.modifiedEndLineNumber)
          added += Math.min(afterLines, change.modifiedEndLineNumber) - change.modifiedStartLineNumber + 1
        if (change.originalEndLineNumber)
          removed += Math.min(beforeLines, change.originalEndLineNumber) - change.originalStartLineNumber + 1
      }
      reportStats(added, removed)
    })
    diff.setModel({ original: before, modified: after })
    return () => {
      subscription.dispose()
      if (instance.current === diff) diff.setModel(null)
      before.dispose()
      after.dispose()
    }
  }, [monaco, path, original, modified])

  useLayoutEffect(() => {
    if (!monaco || !isActive) return
    applyTheme(monaco)
    const observer = new MutationObserver(() => applyTheme(monaco))
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['data-theme', 'data-theme-preset', 'style']
    })
    return () => observer.disconnect()
  }, [monaco, isActive])

  useLayoutEffect(() => {
    if (!monaco || !isActive) return
    const diff = instance.current
    diff?.updateOptions({ renderSideBySide: split, diffWordWrap: wrap ? 'on' : 'off', wordWrap: wrap ? 'on' : 'off' })
    diff?.layout()
  }, [isActive, monaco, split, wrap])

  return (
    <div className="vc-change-diff" aria-label={t.svnDifference} aria-busy={!monaco && !error} ref={container}>
      {!monaco && (error ? <span role="alert">{error}</span> : <span role="status">{t.loadingWorkspace}</span>)}
    </div>
  )
}
