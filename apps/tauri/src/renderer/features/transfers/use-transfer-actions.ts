import { useRef, useState } from 'react'

type TransferAction = 'pause' | 'resume' | 'discard'

export function useTransferActions() {
  const [pendingActions, setPendingActions] = useState<Record<string, TransferAction>>({})
  const [isClearing, setIsClearing] = useState(false)
  const pendingTransferIdsRef = useRef(new Set<string>())
  const isClearingRef = useRef(false)

  const runAction = (id: string, action: TransferAction, handler: (id: string) => Promise<void> | void) => {
    if (pendingTransferIdsRef.current.has(id)) return
    pendingTransferIdsRef.current.add(id)
    setPendingActions((current) => ({ ...current, [id]: action }))
    void Promise.resolve()
      .then(() => handler(id))
      .catch(() => undefined)
      .finally(() => {
        pendingTransferIdsRef.current.delete(id)
        setPendingActions((current) => {
          const next = { ...current }
          delete next[id]
          return next
        })
      })
  }

  const clearTransfers = (ids: string[], handler: (ids: string[]) => Promise<void> | void) => {
    if (!ids.length || isClearingRef.current) return
    isClearingRef.current = true
    setIsClearing(true)
    void Promise.resolve()
      .then(() => handler(ids))
      .catch(() => undefined)
      .finally(() => {
        isClearingRef.current = false
        setIsClearing(false)
      })
  }

  return { pendingActions, isClearing, runAction, clearTransfers }
}
