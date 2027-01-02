import type { ButtonHTMLAttributes } from 'react'
import { AppIcon } from '../../../features/common/app-icon'

type Props = Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children' | 'type'> & {
  visible: boolean
  'aria-label': string
}

export function PasswordToggle({ visible, ...props }: Props) {
  return (
    <button type="button" aria-pressed={visible} onMouseDown={(event) => event.preventDefault()} {...props}>
      <AppIcon name={visible ? 'eye-off' : 'eye'} size={15} />
    </button>
  )
}
