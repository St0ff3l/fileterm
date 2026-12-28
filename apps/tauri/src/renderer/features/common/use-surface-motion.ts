import { useLayoutEffect, useRef, type RefObject } from 'react'
import { refreshAlignedLabels } from '../../components/common/icon-label/icon-label'
import { motionDurationMs } from './motion-duration'

/** Sample the current frame before interrupting an entrance or exit. */
export function useSurfaceMotion(
  ref: RefObject<HTMLElement | null>,
  open: boolean,
  entryTransform: string,
  durationToken = '--duration-sm'
) {
  const nodeRef = useRef<HTMLElement | null>(null)
  const animationRef = useRef<Animation | null>(null)
  useLayoutEffect(() => {
    const node = ref.current
    if (!node?.animate) return
    if (nodeRef.current !== node) {
      animationRef.current?.cancel()
      animationRef.current = null
      nodeRef.current = node
    }
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)')
    const run = () => {
      node.style.animation = 'none'
      const style = getComputedStyle(node)
      const previous = animationRef.current
        ? { opacity: style.opacity, transform: style.transform }
        : { opacity: open ? '0' : '1', transform: open && !reduced.matches ? entryTransform : 'none' }
      animationRef.current?.cancel()
      const target = { opacity: open ? '1' : '0', transform: open || reduced.matches ? 'none' : entryTransform }
      if (reduced.matches) previous.transform = 'none'
      const duration = open ? (reduced.matches ? '--duration-fade' : durationToken) : '--duration-exit'
      animationRef.current = node.animate([previous, target], {
        duration: motionDurationMs(style, duration, 150),
        easing: style.getPropertyValue(open ? '--ease-out' : '--ease-in').trim() || (open ? 'ease-out' : 'ease-in'),
        // Retaining the finished transform can leave the surface on a separately rounded pixel grid.
        fill: open ? 'backwards' : 'both'
      })
      // The opening transform changes the screen-space baseline without resizing the label.
      if (open && entryTransform !== 'none') animationRef.current.onfinish = () => refreshAlignedLabels(node)
    }
    run()
    reduced.addEventListener('change', run)
    return () => reduced.removeEventListener('change', run)
  }, [ref, open, entryTransform, durationToken])
  useLayoutEffect(
    () => () => {
      animationRef.current?.cancel()
      animationRef.current = null
    },
    []
  )
}
