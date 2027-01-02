import type { HTMLAttributes } from 'react'
import './inline-notice.css'

type NoticeProps = HTMLAttributes<HTMLElement> & {
  as?: 'div' | 'p'
  tone: 'info' | 'success' | 'warning' | 'error' | 'neutral' | 'loading'
}

export function InlineNotice({ as: Tag = 'div', tone, className = '', ...props }: NoticeProps) {
  return <Tag className={`inline-notice ${className}`} data-tone={tone} {...props} />
}
