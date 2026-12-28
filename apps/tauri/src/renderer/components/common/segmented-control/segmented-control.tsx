import { memo, useCallback, useId, useLayoutEffect, useRef, type ChangeEvent, type ReactNode } from 'react'
import { SelectionControl } from '../../../features/common/selection-control'
import { AlignedLabel } from '../icon-label/icon-label'
import './segmented-control.css'
import { useSelectionIndicator } from '../../../features/common/use-selection-indicator'

const SegmentRadio = memo(SelectionControl)

export function SegmentedControl<Value extends string>({
  ariaLabel,
  className,
  variant = 'primary',
  fullWidth = false,
  value,
  options,
  onChange
}: {
  ariaLabel: string
  className?: string
  variant?: 'primary' | 'neutral'
  fullWidth?: boolean
  value: Value
  options: readonly { value: Value; label: ReactNode; icon?: ReactNode; title?: string; disabled?: boolean }[]
  onChange(value: Value): void
}) {
  const groupId = useId()
  // Keep the native radio group intact while other inputs in the form change.
  const changeRef = useRef(onChange)
  useLayoutEffect(() => {
    changeRef.current = onChange
  }, [onChange])
  const select = useCallback((event: ChangeEvent<HTMLInputElement>) => {
    changeRef.current(event.currentTarget.value as Value)
  }, [])
  const { rootRef, indicatorRef } = useSelectionIndicator(value, ':scope > .is-selected', options)
  return (
    <div
      ref={rootRef}
      className={`ft-segmented-control${variant === 'neutral' ? ' ft-segmented-control--neutral' : ''}${fullWidth ? ' ft-segmented-control--full-width' : ''}${className ? ` ${className}` : ''}`}
      role="radiogroup"
      aria-label={ariaLabel}
    >
      <span ref={indicatorRef} className="selection-indicator" aria-hidden="true" />
      {options.map((option) => (
        <label
          key={option.value}
          className={`ft-segmented-control__option${value === option.value ? ' is-selected' : ''}${option.disabled ? ' is-disabled' : ''}`}
        >
          <SegmentRadio
            type="radio"
            name={groupId}
            value={option.value}
            checked={value === option.value}
            disabled={option.disabled}
            onChange={select}
          />
          <span className="ft-segmented-control__label" title={option.title}>
            {option.icon}
            {typeof option.label === 'string' ? (
              <AlignedLabel alignTo="button">{option.label}</AlignedLabel>
            ) : (
              option.label
            )}
          </span>
        </label>
      ))}
    </div>
  )
}
