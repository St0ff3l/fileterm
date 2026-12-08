import type { PropsWithChildren, ReactNode } from 'react'
import './local-terminal-frame.css'

export function LocalTerminalFrame({ children, commandPanel }: PropsWithChildren<{ commandPanel?: ReactNode }>) {
  return (
    <div className="local-terminal-frame">
      <div className="local-terminal-frame-left" aria-hidden="true" />
      <div className="local-terminal-surface">{children}</div>
      <div className="local-terminal-frame-right" aria-hidden="true" />
      {commandPanel}
      <div className="local-terminal-frame-bottom" aria-hidden="true" />
    </div>
  )
}
