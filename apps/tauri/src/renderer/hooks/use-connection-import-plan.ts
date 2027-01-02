import { useCallback, useEffect, useRef, useState } from 'react'
import type { ConnectionImportPlan, FileTermDesktopApi } from '@fileterm/core'

export function useConnectionImportPlan(
  desktopApi: FileTermDesktopApi | undefined,
  locked: boolean,
  onError: (scope: string, cause: unknown) => void
) {
  const [connectionImportPlan, setPlan] = useState<ConnectionImportPlan | null>(null)
  const owner = useRef<{ plan: ConnectionImportPlan; api: FileTermDesktopApi } | null>(null)
  const epoch = useRef(0)
  const mounted = useRef(false)
  const lockedRef = useRef(locked)
  const errorRef = useRef(onError)
  errorRef.current = onError
  if (lockedRef.current !== locked) {
    lockedRef.current = locked
    epoch.current++
  }
  const discard = useCallback((api: FileTermDesktopApi, id: string) => {
    void api.discardConnectionJsonImport(id).catch((cause) => {
      if (mounted.current) errorRef.current('释放导入计划', cause)
    })
  }, [])
  const clear = useCallback(
    (expectedId?: string) => {
      if (expectedId && owner.current?.plan.id !== expectedId) return
      epoch.current++
      const previous = owner.current
      owner.current = null
      if (previous) discard(previous.api, previous.plan.id)
      setPlan(null)
    },
    [discard]
  )
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      epoch.current++
      const previous = owner.current
      owner.current = null
      if (previous) discard(previous.api, previous.plan.id)
    }
  }, [discard])
  useEffect(() => {
    if (locked) clear()
  }, [locked, clear])
  const openConnectionImportPreview = (source: 'files' | 'folder' = 'files') => {
    if (!desktopApi || lockedRef.current) return
    const request = ++epoch.current
    void desktopApi.previewConnectionImport(source).then(
      (plan) => {
        if (!plan) return
        if (!mounted.current || lockedRef.current || epoch.current !== request) {
          discard(desktopApi, plan.id)
          return
        }
        const previous = owner.current
        owner.current = { plan, api: desktopApi }
        if (previous && previous.plan.id !== plan.id) discard(previous.api, previous.plan.id)
        setPlan(plan)
      },
      (cause) => {
        if (mounted.current && !lockedRef.current && epoch.current === request) errorRef.current('读取连接配置', cause)
      }
    )
  }
  const setConnectionImportPlan = () => clear()
  return {
    connectionImportPlan,
    setConnectionImportPlan,
    finishConnectionImportPlan: clear,
    openConnectionImportPreview
  }
}
