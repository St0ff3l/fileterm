import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode
} from 'react'
import { createPortal } from 'react-dom'
import { AppIcon } from '../../../features/common/app-icon'
import { AlignedLabel } from '../icon-label/icon-label'
import './dropdown-select.css'
import { useExitPresence } from '../../../features/common/use-exit-presence'
import { useSurfaceMotion } from '../../../features/common/use-surface-motion'

export type DropdownOption = {
  value: string
  label: string
  disabled?: boolean
}

export type DropdownSelectSize = 'md' | 'panel'

// macOS 原生下拉框视觉已经足够好，且与系统语义一致；Windows / Linux 原生
// select 样式与主题脱节，因此仅在这两个平台走自绘 DropdownSelect。需要富内容
// 菜单的调用方可显式 forceCustomMenu，保证三端显示同一套菜单。
const useNativeSelect = () => window.fileterm?.platform === 'darwin'

export function DropdownSelect({
  id,
  value,
  options,
  onChange,
  className,
  placeholder,
  disabled,
  autoFocus,
  size = 'md',
  menuWidth = 'trigger',
  menuPlacement = 'below',
  align = 'auto',
  onKeyDown,
  ariaLabel,
  renderOption,
  renderValue,
  menuClassName,
  portalContainer,
  forceCustomMenu = false,
  diagnosticControl = 'dropdown',
  hideArrow = false
}: {
  id?: string
  value: string
  options: DropdownOption[]
  onChange(value: string): void
  className?: string
  placeholder?: string
  disabled?: boolean
  autoFocus?: boolean
  size?: DropdownSelectSize
  menuWidth?: 'trigger' | 'auto'
  menuPlacement?: 'above' | 'below' | 'auto'
  align?: 'left' | 'right' | 'auto'
  onKeyDown?: (event: ReactKeyboardEvent<HTMLElement>) => void
  ariaLabel?: string
  renderOption?: (option: DropdownOption, selected: boolean) => ReactNode
  renderValue?: (option: DropdownOption) => ReactNode
  menuClassName?: string
  portalContainer?: HTMLElement | null
  forceCustomMenu?: boolean
  diagnosticControl?: 'dropdown' | 'device' | 'group' | 'theme'
  hideArrow?: boolean
}) {
  const nativeSelect = useNativeSelect() && !forceCustomMenu
  const [open, setOpen] = useState(false)
  const present = useExitPresence(open)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const selectRef = useRef<HTMLSelectElement>(null)
  const menuRef = useRef<HTMLDivElement>(null)
  const previousFocusRef = useRef<HTMLElement | null>(null)
  const [arrowSize, setArrowSize] = useState(14)

  const selectedOption = options.find((option) => option.value === value)
  const selectedLabel = selectedOption?.label ?? placeholder ?? value

  useEffect(() => {
    if (hideArrow) return
    const control = nativeSelect ? selectRef.current : triggerRef.current
    if (!control) return

    const updateArrowSize = (height: number) => {
      const nextSize = Math.max(12, Math.min(20, Math.round(height * 0.45)))
      setArrowSize((current) => (current === nextSize ? current : nextSize))
    }

    if (typeof ResizeObserver === 'undefined') {
      updateArrowSize(control.getBoundingClientRect().height)
      return
    }
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return
      updateArrowSize(entry.borderBoxSize?.[0]?.blockSize ?? control.getBoundingClientRect().height)
    })
    observer.observe(control)
    return () => observer.disconnect()
  }, [nativeSelect, hideArrow])

  const focusMenuItem = useCallback((direction: 'first' | 'last' | 'next' | 'previous') => {
    const menu = menuRef.current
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

  const closeMenu = useCallback(() => {
    window.fileterm?.reportRendererActivity?.(`${diagnosticControl}-close`)
    setOpen(false)
    const previousFocus = previousFocusRef.current
    if (previousFocus?.isConnected) {
      previousFocus.focus()
    }
  }, [diagnosticControl])

  const toggleMenu = useCallback(() => {
    if (disabled) return
    if (open) {
      closeMenu()
    } else {
      previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null
      window.fileterm?.reportRendererActivity?.(`${diagnosticControl}-open`)
      setOpen(true)
    }
  }, [disabled, open, closeMenu, diagnosticControl])

  useEffect(() => {
    if (!open) return
    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target
      if (!(target instanceof Node)) return
      if (triggerRef.current?.contains(target)) return
      if (menuRef.current?.contains(target)) return
      closeMenu()
    }
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key === 'Escape') closeMenu()
    }
    window.addEventListener('pointerdown', handlePointerDown, true)
    window.addEventListener('keydown', handleEscape)
    const frame = window.requestAnimationFrame(() => focusMenuItem('first'))
    return () => {
      window.removeEventListener('pointerdown', handlePointerDown, true)
      window.removeEventListener('keydown', handleEscape)
      window.cancelAnimationFrame(frame)
    }
  }, [open, closeMenu, focusMenuItem])

  useLayoutEffect(() => {
    if (!open) return
    const trigger = triggerRef.current
    const menu = menuRef.current
    if (!trigger || !menu) return

    const rect = trigger.getBoundingClientRect()
    // The portal lives outside the trigger's size and typography overrides.
    menu.style.fontSize = getComputedStyle(trigger).fontSize
    // Resolve trigger width before measuring wrapping and viewport placement.
    // There is no follow-up React commit to correct dimensions afterwards.
    menu.style.minWidth = menuWidth === 'trigger' ? `${rect.width}px` : ''
    const menuRect = menu.getBoundingClientRect()
    const viewportMargin = 8
    const belowTop = rect.bottom + 4
    const aboveTop = rect.top - menuRect.height - 4
    const shouldPlaceAbove =
      menuPlacement === 'above' ||
      (menuPlacement === 'auto' && belowTop + menuRect.height > window.innerHeight - viewportMargin)
    menu.dataset.placement = shouldPlaceAbove ? 'above' : 'below'
    const top = shouldPlaceAbove ? aboveTop : belowTop
    const minWidth = menuWidth === 'trigger' ? rect.width : menuRect.width
    const shouldAlignRight =
      align === 'right' || (align === 'auto' && rect.left + menuRect.width > window.innerWidth - viewportMargin)
    const maxTop = Math.max(viewportMargin, window.innerHeight - menuRect.height - viewportMargin)

    // DOM-derived geometry must not schedule another React layout commit.
    menu.style.left = shouldAlignRight
      ? 'auto'
      : `${Math.min(
          Math.max(viewportMargin, window.innerWidth - menuRect.width - viewportMargin),
          Math.max(viewportMargin, rect.left)
        )}px`
    menu.style.right = shouldAlignRight ? `${Math.max(viewportMargin, window.innerWidth - rect.right)}px` : 'auto'
    menu.style.top = `${Math.min(maxTop, Math.max(viewportMargin, top))}px`
    menu.style.minWidth = `${minWidth}px`
  }, [open, options, menuWidth, menuPlacement, align])

  useSurfaceMotion(menuRef, open, 'translateY(var(--dropdown-enter-offset, -4px))')

  const handleSelect = (optionValue: string) => {
    onChange(optionValue)
    closeMenu()
  }

  if (nativeSelect) {
    return (
      <span className={`ft-select-shell ${size === 'panel' ? 'ft-select-shell--panel' : ''} ${className ?? ''}`.trim()}>
        <span className="ft-select-shell__value">
          {selectedOption && renderValue ? renderValue(selectedOption) : selectedLabel}
        </span>
        <select
          ref={selectRef}
          id={id}
          autoFocus={autoFocus}
          aria-label={ariaLabel}
          disabled={disabled}
          value={value}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={onKeyDown}
        >
          {options.map((option) => (
            <option key={option.value} value={option.value} disabled={option.disabled}>
              {option.label}
            </option>
          ))}
        </select>
        {hideArrow ? null : <AppIcon className="ft-select-shell__icon" name="chevron-down" size={arrowSize} />}
      </span>
    )
  }

  const triggerContent = selectedOption && renderValue ? renderValue(selectedOption) : selectedLabel
  const menuElement = (
    <div
      ref={menuRef}
      data-exiting={!open || undefined}
      inert={!open}
      aria-hidden={!open || undefined}
      className={`context-menu dropdown-select-menu ${menuClassName ?? ''}`.trim()}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        if (event.key === 'ArrowDown') {
          event.preventDefault()
          focusMenuItem('next')
        } else if (event.key === 'ArrowUp') {
          event.preventDefault()
          focusMenuItem('previous')
        } else if (event.key === 'Home') {
          event.preventDefault()
          focusMenuItem('first')
        } else if (event.key === 'End') {
          event.preventDefault()
          focusMenuItem('last')
        }
      }}
      role="menu"
      style={{ position: 'fixed' }}
    >
      {options.map((option) => (
        <button
          key={option.value}
          className={`${option.value === value ? 'is-selected' : ''} ${renderOption ? 'has-custom-content' : ''}`.trim()}
          disabled={option.disabled}
          onClick={() => handleSelect(option.value)}
          role="menuitem"
          type="button"
        >
          {renderOption ? (
            renderOption(option, option.value === value)
          ) : (
            <>
              <span className="dropdown-select-check-slot">
                {option.value === value ? <AppIcon className="dropdown-select-check" name="check" size={14} /> : null}
              </span>
              <AlignedLabel className="dropdown-select-label" alignTo="button">
                {option.label}
              </AlignedLabel>
            </>
          )}
        </button>
      ))}
    </div>
  )

  const activeFullscreen = typeof document === 'undefined' ? null : document.fullscreenElement
  const defaultPortalTarget =
    activeFullscreen && triggerRef.current && activeFullscreen.contains(triggerRef.current)
      ? activeFullscreen
      : typeof document === 'undefined'
        ? null
        : document.body
  const portalTarget = portalContainer ?? defaultPortalTarget

  return (
    <>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        autoFocus={autoFocus}
        aria-label={ariaLabel}
        className={`dropdown-select-trigger ${size === 'panel' ? 'dropdown-select-trigger--panel' : ''} ${className ?? ''}`.trim()}
        disabled={disabled}
        aria-expanded={open}
        aria-haspopup="menu"
        onClick={toggleMenu}
        onKeyDown={onKeyDown}
      >
        {typeof triggerContent === 'string' ? (
          <AlignedLabel className="dropdown-select-value" alignTo="field">
            {triggerContent}
          </AlignedLabel>
        ) : (
          <span className="dropdown-select-value">{triggerContent}</span>
        )}
        {hideArrow ? null : <AppIcon className="dropdown-select-arrow" name="chevron-down" size={arrowSize} />}
      </button>
      {present && portalTarget ? createPortal(menuElement, portalTarget) : null}
    </>
  )
}
