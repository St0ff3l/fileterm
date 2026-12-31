import { useCallback, useEffect, useRef, type InputHTMLAttributes, type Ref } from 'react'
import './checkbox.css'

export type CheckboxSize = 'sm' | 'md' | 'lg'

export type CheckboxProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'type' | 'size'> & {
  ref?: Ref<HTMLInputElement>
  size?: CheckboxSize
  indeterminate?: boolean
}

/**
 * Shared rounded-square native checkbox with optional indeterminate state.
 * Preserves native keyboard, form, and accessibility semantics while styling
 * strictly through semantic theme tokens.
 */
export function Checkbox({ ref, size = 'md', indeterminate = false, className = '', ...rest }: CheckboxProps) {
  const innerRef = useRef<HTMLInputElement | null>(null)

  const setRef = useCallback(
    (node: HTMLInputElement | null) => {
      innerRef.current = node
      if (typeof ref === 'function') ref(node)
      else if (ref) ref.current = node
    },
    [ref]
  )

  useEffect(() => {
    if (innerRef.current) {
      innerRef.current.indeterminate = indeterminate
    }
  }, [indeterminate])

  const classes = ['ft-checkbox', `ft-checkbox--${size}`, className].filter(Boolean).join(' ')
  return <input {...rest} ref={setRef} type="checkbox" className={classes} />
}
