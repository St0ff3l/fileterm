import { useCallback, useEffect, useRef, useState } from 'react'
import type { SshKeyImportSource, SshKeyMetadata } from '@fileterm/core'

export function useSshKeyLibrary() {
  const desktopApi = window.fileterm
  const [keys, setKeys] = useState<SshKeyMetadata[]>([])
  const [loading, setLoading] = useState(Boolean(desktopApi))
  const [error, setError] = useState<string | null>(null)
  const revision = useRef(0)

  const refresh = useCallback(async () => {
    if (!desktopApi) return
    const request = ++revision.current
    try {
      const result = await desktopApi.listSshKeys()
      if (request === revision.current) {
        setKeys(result)
        setError(null)
      }
    } catch (nextError) {
      if (request === revision.current) setError(errorMessage(nextError))
    } finally {
      if (request === revision.current) setLoading(false)
    }
  }, [desktopApi])

  useEffect(() => {
    void refresh()
    const unsubscribe = desktopApi?.onSshKeysChanged((nextKeys) => {
      revision.current++
      setKeys(nextKeys)
      setLoading(false)
      setError(null)
    })
    return () => {
      revision.current++
      unsubscribe?.()
    }
  }, [desktopApi, refresh])

  const selectKeyFile = useCallback(async () => {
    if (!desktopApi) return null
    try {
      const selection = await desktopApi.selectSshKeyFile()
      setError(null)
      return selection
    } catch (nextError) {
      setError(errorMessage(nextError))
      throw nextError
    }
  }, [desktopApi])

  const importKey = useCallback(
    async (note = '', source?: SshKeyImportSource) => {
      if (!desktopApi) return null
      try {
        const result = await desktopApi.importSshKey({ note, ...(source ?? {}) })
        if (result) {
          setKeys((current) => [result.key, ...current.filter((key) => key.id !== result.key.id)])
        }
        setError(null)
        return result
      } catch (nextError) {
        setError(errorMessage(nextError))
        throw nextError
      }
    },
    [desktopApi]
  )

  const updateNote = useCallback(
    async (keyId: string, note: string) => {
      if (!desktopApi) return
      try {
        const updated = await desktopApi.updateSshKeyNote(keyId, note)
        setKeys((current) => current.map((key) => (key.id === keyId ? updated : key)))
        setError(null)
      } catch (nextError) {
        setError(errorMessage(nextError))
        throw nextError
      }
    },
    [desktopApi]
  )

  const deleteKey = useCallback(
    async (keyId: string) => {
      if (!desktopApi) return
      try {
        await desktopApi.deleteSshKey(keyId)
        setKeys((current) => current.filter((key) => key.id !== keyId))
        setError(null)
      } catch (nextError) {
        setError(errorMessage(nextError))
        throw nextError
      }
    },
    [desktopApi]
  )

  const clearError = useCallback(() => setError(null), [])

  return { keys, loading, error, clearError, refresh, selectKeyFile, importKey, updateNote, deleteKey }
}

function errorMessage(error: unknown) {
  const message = error instanceof Error ? error.message : String(error)
  return message.replace(/Error invoking remote method '[^']+':\s*/i, '').trim()
}
