import { useCallback, useEffect, useRef, useState } from 'react'
import type { ActionApprovalRequest, FileTermDesktopApi } from '@fileterm/core'

// Match the runtime's ACTION_APPROVAL_TIMEOUT; the runtime makes the final decision.
const APPROVAL_TIMEOUT_MS = 120_000

type PendingApproval = {
  request: ActionApprovalRequest
  deadline: number
  timer: ReturnType<typeof setTimeout>
}

export function useActionApprovalQueue(
  desktopApi: FileTermDesktopApi | undefined,
  enabled: boolean,
  locked: boolean,
  setError: (message: string) => void
) {
  const [queue, setQueue] = useState<PendingApproval[]>([])
  const queueRef = useRef<PendingApproval[]>([])
  const [busy, setBusy] = useState<PendingApproval | null>(null)
  const busyRef = useRef(new Set<PendingApproval>())
  const [acknowledged, setAcknowledged] = useState<PendingApproval | null>(null)

  const remove = useCallback((entry: PendingApproval) => {
    clearTimeout(entry.timer)
    queueRef.current = queueRef.current.filter((item) => item !== entry)
    setQueue(queueRef.current)
    setAcknowledged((current) => (current === entry ? null : current))
  }, [])

  const enqueue = useCallback(
    (request: ActionApprovalRequest) => {
      if (
        request.source === 'ai-copilot' ||
        queueRef.current.some((item) => item.request.requestId === request.requestId)
      ) {
        return
      }
      const entry: PendingApproval = {
        request,
        deadline: performance.now() + APPROVAL_TIMEOUT_MS,
        timer: setTimeout(() => remove(entry), APPROVAL_TIMEOUT_MS)
      }
      queueRef.current = [...queueRef.current, entry]
      setQueue(queueRef.current)
    },
    [remove]
  )

  useEffect(() => {
    if (!desktopApi || !enabled) return
    const unsubscribe = desktopApi.onActionApprovalRequest(enqueue)
    return () => {
      unsubscribe()
      queueRef.current.forEach((entry) => clearTimeout(entry.timer))
      queueRef.current = []
      setQueue([])
      setAcknowledged(null)
    }
  }, [desktopApi, enabled, enqueue])

  useEffect(() => {
    if (locked) setAcknowledged(null)
  }, [locked])

  const active = queue[0]
  const resolveActionApproval = useCallback(
    async (approved: boolean) => {
      const entry = active
      if (!desktopApi || !entry || locked || queueRef.current[0] !== entry || busyRef.current.has(entry)) return
      if (performance.now() >= entry.deadline) {
        remove(entry)
        return
      }
      if (approved && entry.request.requiresRiskAcknowledgement && acknowledged !== entry) return
      busyRef.current.add(entry)
      setBusy(entry)
      try {
        await desktopApi.resolveActionApproval(entry.request.requestId, approved)
        remove(entry)
      } catch (cause) {
        if (queueRef.current.includes(entry)) setError(cause instanceof Error ? cause.message : String(cause))
      } finally {
        busyRef.current.delete(entry)
        setBusy((current) => (current === entry ? null : current))
      }
    },
    [active, acknowledged, desktopApi, locked, remove, setError]
  )

  return {
    actionApprovalRequests: queue.map((entry) => entry.request),
    resolvingActionApprovalId: busy === active ? (active?.request.requestId ?? null) : null,
    riskAcknowledgedRequestId: acknowledged === active ? (active?.request.requestId ?? null) : null,
    setRiskAcknowledgedRequestId: (requestId: string | null) => {
      setAcknowledged(requestId && active?.request.requestId === requestId ? active : null)
    },
    resolveActionApproval
  }
}
