import { useCallback, useEffect, useRef, useState } from 'react'
import type {
  FileContentSnapshot,
  FileEditorWindowInput,
  FileTermDesktopApi,
  LocalFileItem,
  RemoteFileItem,
  WorkspaceSnapshot
} from '@fileterm/core'
import type { AppLocale } from '../i18n'

const TEXT_EDITOR_MAX_BYTES = 16 * 1024 * 1024
const LIKELY_BINARY_FILE_EXTENSIONS = new Set([
  '.7z',
  '.a',
  '.apk',
  '.bin',
  '.bz2',
  '.class',
  '.db',
  '.dll',
  '.dmg',
  '.exe',
  '.gif',
  '.gz',
  '.ico',
  '.img',
  '.iso',
  '.jar',
  '.jpeg',
  '.jpg',
  '.mp3',
  '.mp4',
  '.o',
  '.otf',
  '.pdf',
  '.png',
  '.pyc',
  '.rar',
  '.so',
  '.tar',
  '.tgz',
  '.ttf',
  '.war',
  '.webp',
  '.xz',
  '.zip'
])

type FileEditorErrorDetails = {
  item?: RemoteFileItem
  targetPath?: string
}

type UseFileEditorOptions = {
  activeTabId: string | null
  desktopApi?: FileTermDesktopApi
  formatError(scope: string, error: unknown, details?: FileEditorErrorDetails): string
  isFileEditorWindow: boolean
  onApplySnapshot(snapshot: WorkspaceSnapshot): void
  onLocalFileSaved?(): Promise<void>
  onStatusMessage(message: string): void
  windowInput: FileEditorWindowInput | null
}

function parseApproximateFileSize(size: string): number | null {
  if (!size || size === '-') {
    return null
  }

  const match = size.trim().match(/^([\d.]+)\s*([A-Za-z]+)$/)
  if (!match) {
    return null
  }

  const amount = Number.parseFloat(match[1])
  if (!Number.isFinite(amount)) {
    return null
  }

  const units: Record<string, number> = {
    B: 1,
    KB: 1024,
    MB: 1024 ** 2,
    GB: 1024 ** 3,
    TB: 1024 ** 4
  }

  return Math.round(amount * (units[match[2].toUpperCase()] ?? 1))
}

function isLikelyBinaryFile(name: string) {
  const lowerName = name.toLowerCase()
  if (lowerName.endsWith('.tar.gz')) {
    return true
  }

  const dotIndex = lowerName.lastIndexOf('.')
  return dotIndex >= 0 && LIKELY_BINARY_FILE_EXTENSIONS.has(lowerName.slice(dotIndex))
}

export function getRemoteFileEditorBlockReason(item: RemoteFileItem, locale: AppLocale): string | null {
  if (item.type !== 'file') {
    return null
  }

  if (isLikelyBinaryFile(item.name)) {
    return locale === 'zhCN'
      ? '这个文件看起来像二进制/镜像文件，不适合直接在文本编辑器里打开。建议先下载后用专用工具处理。'
      : 'This file looks like a binary or disk image, so it is not suitable for the text editor. Download it and open it with a dedicated tool instead.'
  }

  const approximateSize = parseApproximateFileSize(item.size)
  if (approximateSize !== null && approximateSize > TEXT_EDITOR_MAX_BYTES) {
    const maxSizeLabel = `${Math.round(TEXT_EDITOR_MAX_BYTES / (1024 * 1024))} MB`
    return locale === 'zhCN'
      ? `这个文件约为 ${item.size}，超过内置文本编辑器建议上限 ${maxSizeLabel}。为避免卡住文件面板，请先下载后再编辑。`
      : `This file is about ${item.size}, which exceeds the built-in editor recommendation of ${maxSizeLabel}. Download it first to avoid freezing the file pane.`
  }

  return null
}

function useLatestRef<T>(value: T) {
  const ref = useRef(value)
  ref.current = value
  return ref
}

export function useFileEditor({
  activeTabId,
  desktopApi,
  formatError,
  isFileEditorWindow,
  onApplySnapshot,
  onLocalFileSaved,
  onStatusMessage,
  windowInput
}: UseFileEditorOptions) {
  const [file, setFile] = useState<FileContentSnapshot | null>(null)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [isLoading, setIsLoading] = useState(false)
  const [isSaving, setIsSaving] = useState(false)
  const savingRef = useRef(false)
  const [isDirty, setIsDirty] = useState(false)
  const formatErrorRef = useLatestRef(formatError)
  const onApplySnapshotRef = useLatestRef(onApplySnapshot)
  const onLocalFileSavedRef = useLatestRef(onLocalFileSaved)
  const onStatusMessageRef = useLatestRef(onStatusMessage)

  const readGeneration = useRef(0)
  const load = useCallback(
    async (input: FileEditorWindowInput, encoding: string) => {
      if (!desktopApi || savingRef.current) return
      const generation = ++readGeneration.current
      setIsLoading(true)
      try {
        const tabId = input.tabId ?? (isFileEditorWindow ? undefined : activeTabId)
        if (input.source === 'remote' && !tabId) throw new Error('远程文件编辑器缺少会话标识，已阻止读取和保存')
        const readEncoding = encoding === 'utf-8' ? 'utf-8-preserve-bom' : encoding
        const content =
          input.source === 'local'
            ? await desktopApi.readLocalFile(input.path, readEncoding)
            : await desktopApi.readRemoteFile(tabId!, input.path, readEncoding)
        if (generation !== readGeneration.current) return
        const marked = encoding === 'utf-8' && content.startsWith('\uFEFF')
        setFile({ ...input, encoding: marked ? 'utf-8-bom' : encoding, content: marked ? content.slice(1) : content })
        setErrorMessage(null)
        setIsDirty(false)
      } catch (error) {
        if (generation === readGeneration.current)
          setErrorMessage(formatErrorRef.current('打开文件编辑器', error, { targetPath: input.path }))
      } finally {
        if (generation === readGeneration.current) setIsLoading(false)
      }
    },
    [desktopApi, isFileEditorWindow, isFileEditorWindow ? null : activeTabId]
  )

  useEffect(() => {
    if (!isFileEditorWindow || !windowInput) return
    setFile(null)
    setErrorMessage(null)
    void load(windowInput, windowInput.encoding ?? 'utf-8')
    return () => {
      readGeneration.current++
    }
  }, [
    load,
    isFileEditorWindow,
    windowInput?.encoding,
    windowInput?.name,
    windowInput?.path,
    windowInput?.source,
    windowInput?.tabId
  ])

  const openLocalFile = useCallback(
    async (item: LocalFileItem) => {
      if (!desktopApi) {
        return
      }

      await desktopApi.openFileEditorWindow({
        source: 'local',
        path: item.path,
        name: item.name,
        encoding: 'utf-8'
      })
    },
    [desktopApi]
  )

  const openRemoteFile = useCallback(
    async (tabId: string, item: RemoteFileItem, locale: AppLocale) => {
      if (!desktopApi) {
        return
      }

      const blockReason = getRemoteFileEditorBlockReason(item, locale)
      if (blockReason) {
        onStatusMessageRef.current(blockReason)
        return
      }

      await desktopApi.openFileEditorWindow({
        source: 'remote',
        path: item.path,
        name: item.name,
        tabId,
        encoding: 'utf-8'
      })
    },
    [desktopApi]
  )

  const save = useCallback(
    async (content: string, encoding: string) => {
      if (!desktopApi || !file || isLoading) {
        return
      }
      if (savingRef.current) {
        return
      }

      try {
        savingRef.current = true
        setIsSaving(true)
        if (file.source === 'local') {
          await desktopApi.writeLocalFile(file.path, content, encoding)
          if (!isFileEditorWindow) {
            await onLocalFileSavedRef.current?.()
          }
        } else {
          const tabId = isFileEditorWindow ? file.tabId : (file.tabId ?? activeTabId)
          if (!tabId) {
            throw new Error('远程文件编辑器缺少会话标识，已阻止保存')
          }
          onApplySnapshotRef.current(await desktopApi.writeRemoteFile(tabId, file.path, content, encoding))
        }

        setFile((current) => (current ? { ...current, content, encoding } : current))
        setErrorMessage(null)
        setIsDirty(false)
      } catch (error) {
        console.error('[FileTerm] 保存文件', error)
        setErrorMessage(formatErrorRef.current('保存文件', error, { targetPath: file.path }))
      } finally {
        savingRef.current = false
        setIsSaving(false)
      }
    },
    [activeTabId, desktopApi, file, isFileEditorWindow, isLoading]
  )

  const reloadWithEncoding = useCallback(
    async (encoding: string) => {
      const input = file ?? windowInput
      if (input && !isDirty && !isLoading) await load(input, encoding)
    },
    [file, windowInput, isDirty, isLoading, load]
  )

  const close = useCallback(() => {
    setFile(null)
    setErrorMessage(null)
    setIsDirty(false)
  }, [])

  const checkDirty = useCallback(
    (content: string, encoding: string) => {
      setIsDirty(Boolean(file && (content !== file.content || encoding !== (file.encoding ?? 'utf-8'))))
    },
    [file]
  )

  return {
    checkDirty,
    close,
    errorMessage,
    file,
    isBusy: isLoading || isSaving,
    isDirty,
    isLoading,
    isSaving,
    openLocalFile,
    openRemoteFile,
    reloadWithEncoding,
    save,
    setErrorMessage,
    setFile
  }
}
