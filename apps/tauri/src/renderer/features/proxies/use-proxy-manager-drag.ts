import { useRef, useState, type PointerEvent } from 'react'
import { usePointerSortFallback, type PointerSortTarget } from '../../hooks/use-pointer-sort-fallback'
import { managerDropClass, resolveManagerDropPosition } from '../common/manager-drag'
import { targetsNestedManagerControl } from '../common/manager-interactions'

const rowKind = 'proxy-manager-entry'
type InsertPosition = 'top' | 'bottom'

export function useProxyManagerDrag(
  enabled: boolean,
  onMove: (id: string, targetId: string, position: InsertPosition) => void
) {
  const [dragging, setDragging] = useState<string | null>(null)
  const [drop, setDrop] = useState<{ id: string; position: InsertPosition } | null>(null)
  const suppressOpen = useRef(false)

  const clearDrag = () => {
    setDragging(null)
    setDrop(null)
    window.setTimeout(() => {
      suppressOpen.current = false
    }, 0)
  }

  const resolveDrop = (id: string, target: PointerSortTarget | null, y: number) => {
    if (!enabled || !target || target.kind !== rowKind || target.id === id) return null
    const position = resolveManagerDropPosition(target.element, y, false)
    return position === 'inside' ? null : { id: target.id, position }
  }

  const handlePointerDown = usePointerSortFallback<string>({
    onStart(id) {
      suppressOpen.current = true
      setDragging(id)
    },
    onTarget(id, target, y) {
      setDrop(resolveDrop(id, target, y))
    },
    onDrop(id, target, y) {
      const destination = resolveDrop(id, target, y)
      if (destination) onMove(id, destination.id, destination.position)
      clearDrag()
    },
    onCancel: clearDrag
  })

  return {
    suppressOpen,
    rowProps(id: string) {
      if (!enabled) return undefined
      return {
        'data-fileterm-sort-id': id,
        'data-fileterm-sort-kind': rowKind,
        onPointerDown(event: PointerEvent<HTMLDivElement>) {
          if (!targetsNestedManagerControl(event)) handlePointerDown(event, id)
        }
      }
    },
    rowClass(id: string) {
      if (!enabled) return ''
      return dragging === id ? 'dragging' : managerDropClass(drop?.id === id, drop?.position ?? null)
    }
  }
}
