import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent
} from 'react'
import { createPortal } from 'react-dom'
import { t } from '../../i18n'
import { AppIcon } from './app-icon'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'

export type ContextMenuEntry = {
  label?: string
  shortcut?: string
  checked?: boolean
  disabled?: boolean
  danger?: boolean
  action?(): void
  separator?: boolean
  submenu?: ContextMenuEntry[]
}

export function ContextMenu({
  align = 'start',
  autoFocus = true,
  className,
  items,
  onClose,
  position,
  viewportMargin = 8
}: {
  align?: 'start' | 'end'
  /** Pointer-opened menus should not draw an initial keyboard focus ring. */
  autoFocus?: boolean
  className?: string
  items: ContextMenuEntry[]
  onClose(): void
  position: { x: number; y: number }
  viewportMargin?: number
}) {
  const menuRef = useRef<HTMLDivElement | null>(null)
  const children = useRef<Array<HTMLDivElement | null>>([])
  const [branches, setBranches] = useState<Array<{ index: number; trigger: HTMLButtonElement; keyboard: boolean }>>([])
  const levels: ContextMenuEntry[][] = [items]
  for (const branch of branches) {
    const submenu = levels.at(-1)?.[branch.index]?.submenu
    if (!submenu) break
    levels.push(submenu)
  }
  const hoverTimer = useRef<number | undefined>(undefined)
  const cancelHover = () => window.clearTimeout(hoverTimer.current)
  useEffect(() => cancelHover, [])
  const previousFocusRef = useRef<HTMLElement | null>(null)
  const onCloseRef = useRef(onClose)

  useLayoutEffect(() => {
    onCloseRef.current = onClose
  }, [onClose])

  const focusMenuItem = useCallback((direction: 'first' | 'last' | 'next' | 'previous', menu = menuRef.current) => {
    if (!menu) return
    const buttons = Array.from(menu.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'))
    if (!buttons.length) return
    const currentIndex = buttons.indexOf(document.activeElement as HTMLButtonElement)
    const nextIndex =
      direction === 'first'
        ? 0
        : direction === 'last'
          ? buttons.length - 1
          : direction === 'next'
            ? (Math.max(currentIndex, -1) + 1) % buttons.length
            : (currentIndex <= 0 ? buttons.length : currentIndex) - 1
    buttons[nextIndex]?.focus()
  }, [])

  useEffect(() => {
    previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null
    const inSubmenu = (target: EventTarget | null) =>
      target instanceof Node && children.current.some((child) => child?.contains(target))
    const handlePointerDown = (event: PointerEvent) => {
      const menu = menuRef.current
      const target = event.target
      if (!(target instanceof Node) || !menu) {
        onCloseRef.current()
        return
      }
      if (!menu.contains(target) && !inSubmenu(target)) {
        onCloseRef.current()
      }
    }

    const handleEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onCloseRef.current()
      }
    }

    const handleBlur = () => onCloseRef.current()
    const handleViewportChange = (event: Event) => {
      if (event.target instanceof Node && (menuRef.current?.contains(event.target) || inSubmenu(event.target))) return
      onCloseRef.current()
    }

    window.addEventListener('pointerdown', handlePointerDown, true)
    window.addEventListener('keydown', handleEscape)
    window.addEventListener('blur', handleBlur)
    window.addEventListener('resize', handleViewportChange)
    window.addEventListener('scroll', handleViewportChange, true)
    return () => {
      window.removeEventListener('pointerdown', handlePointerDown, true)
      window.removeEventListener('keydown', handleEscape)
      window.removeEventListener('blur', handleBlur)
      window.removeEventListener('resize', handleViewportChange)
      window.removeEventListener('scroll', handleViewportChange, true)
      const previousFocus = previousFocusRef.current
      if (
        previousFocus?.isConnected &&
        (document.activeElement === document.body ||
          menuRef.current?.contains(document.activeElement) ||
          inSubmenu(document.activeElement))
      ) {
        previousFocus.focus()
      }
    }
  }, [])

  useEffect(() => {
    if (!autoFocus) {
      return
    }
    const frame = window.requestAnimationFrame(() => focusMenuItem('first'))
    return () => window.cancelAnimationFrame(frame)
  }, [autoFocus, focusMenuItem, items, position])

  useLayoutEffect(() => {
    const menu = menuRef.current
    if (!menu) {
      return
    }

    const rect = menu.getBoundingClientRect()
    const left = align === 'end' ? position.x - rect.width : position.x
    const maxLeft = Math.max(viewportMargin, window.innerWidth - rect.width - viewportMargin)
    const maxTop = Math.max(viewportMargin, window.innerHeight - rect.height - viewportMargin)

    // Position is derived from this DOM node's measured dimensions. Updating
    // React state here would enqueue another synchronous layout update. Keep
    // measurement out of the React update chain, even when coordinates change.
    const nextLeft = `${Math.min(maxLeft, Math.max(viewportMargin, left))}px`
    const nextTop = `${Math.min(maxTop, Math.max(viewportMargin, position.y))}px`
    if (menu.style.left !== nextLeft) menu.style.left = nextLeft
    if (menu.style.top !== nextTop) menu.style.top = nextTop
  }, [align, items, position.x, position.y, viewportMargin])

  useLayoutEffect(() => {
    let leftward = false
    branches.forEach((branch, index) => {
      const parent = index === 0 ? menuRef.current : children.current[index - 1]
      const child = children.current[index]
      if (!parent || !child) return
      const box = parent.getBoundingClientRect()
      const anchor = branch.trigger.getBoundingClientRect()
      const { width, height } = child.getBoundingClientRect()
      if (box.right + width > window.innerWidth - viewportMargin) leftward = true
      else if (box.left - width < viewportMargin) leftward = false
      const left = leftward ? box.left - width + 1 : box.right - 1
      child.style.left = Math.max(viewportMargin, Math.min(left, window.innerWidth - width - viewportMargin)) + 'px'
      child.style.top =
        Math.max(viewportMargin, Math.min(anchor.top - 5, window.innerHeight - height - viewportMargin)) + 'px'
      if (branch.keyboard && index === branches.length - 1) focusMenuItem('first', child)
    })
  }, [branches, focusMenuItem, viewportMargin, position.x, position.y])

  function handleKey(event: ReactKeyboardEvent<HTMLDivElement>, depth: number) {
    cancelHover()
    const menu = event.currentTarget
    if (depth > 0 && (event.key === 'ArrowLeft' || event.key === 'Escape')) {
      event.preventDefault()
      event.stopPropagation()
      branches[depth - 1]?.trigger.focus()
      setBranches(branches.slice(0, depth - 1))
      return
    }
    const direction =
      event.key === 'ArrowDown'
        ? 'next'
        : event.key === 'ArrowUp'
          ? 'previous'
          : event.key === 'Home'
            ? 'first'
            : event.key === 'End'
              ? 'last'
              : null
    if (direction) {
      event.preventDefault()
      if (branches.length > depth) setBranches(branches.slice(0, depth))
      focusMenuItem(direction, menu)
    }
  }

  function entries(rows: ContextMenuEntry[], depth = 0) {
    const branch = branches[depth]
    return rows.map((item, index) => {
      if (item.separator) return <span key={`sep-${index}`} className="context-menu-separator" role="separator" />
      const expandable = Boolean(item.submenu?.length)
      const open = (trigger: HTMLButtonElement, keyboard: boolean) => {
        cancelHover()
        const next = branches.slice(0, depth)
        if (expandable && !item.disabled) next.push({ index, trigger, keyboard })
        setBranches(next)
      }
      return (
        <button
          key={`${item.label}-${index}`}
          className={item.danger ? 'is-danger' : ''}
          disabled={item.disabled}
          aria-haspopup={expandable ? 'menu' : undefined}
          aria-expanded={expandable ? branch?.index === index : undefined}
          onMouseEnter={
            !branch && !expandable
              ? undefined
              : (event) => {
                  const trigger = event.currentTarget
                  cancelHover()
                  // Allow diagonal travel across adjacent rows into the open submenu.
                  if (branch && branch.index !== index)
                    hoverTimer.current = window.setTimeout(() => open(trigger, false), 180)
                  else if (expandable) open(trigger, false)
                }
          }
          onKeyDown={(event) => {
            if (expandable && event.key === 'ArrowRight') {
              event.preventDefault()
              open(event.currentTarget, true)
            }
          }}
          onClick={(event) => {
            if (expandable) {
              open(event.currentTarget, true)
              return
            }
            try {
              item.action?.()
            } finally {
              onClose()
            }
          }}
          role="menuitem"
          type="button"
        >
          <AlignedLabel alignTo="button">{item.label ?? ''}</AlignedLabel>
          {item.shortcut ? (
            <AlignedLabel alignTo="button" className="context-menu-shortcut">
              {item.shortcut}
            </AlignedLabel>
          ) : null}
          {expandable ? <AppIcon name="chevron-right" size={13} /> : null}
          {item.checked !== undefined ? (
            <span className="context-menu-check" aria-hidden="true">
              {item.checked ? '✓' : ''}
            </span>
          ) : null}
        </button>
      )
    })
  }

  const menuElement = (
    <>
      <div
        ref={menuRef}
        className={`context-menu ${className ?? ''}`.trim()}
        onClick={(event) => event.stopPropagation()}
        onKeyDown={(event) => handleKey(event, 0)}
        role="menu"
        style={{ left: position.x, top: position.y }}
      >
        {entries(items)}
        <button className="context-close" role="menuitem" type="button" onClick={onClose}>
          <AlignedLabel alignTo="button">{t.closeTab}</AlignedLabel>
        </button>
      </div>
      {levels.slice(1).map((rows, index) => (
        <div
          key={branches
            .slice(0, index + 1)
            .map((entry) => entry.index)
            .join('-')}
          ref={(node) => {
            children.current[index] = node
          }}
          onMouseEnter={cancelHover}
          role="menu"
          aria-label={levels[index]?.[branches[index]!.index]?.label}
          className="context-menu context-submenu"
          onClick={(event) => event.stopPropagation()}
          onKeyDown={(event) => handleKey(event, index + 1)}
        >
          {entries(rows, index + 1)}
        </div>
      ))}
    </>
  )

  if (typeof document === 'undefined') {
    return menuElement
  }

  return createPortal(menuElement, document.body)
}
