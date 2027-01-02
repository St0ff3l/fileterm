import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { useRef } from 'react'
import { Button } from '../../components/common'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { VerticalScrollbar } from '../common/vertical-scrollbar'

type WorkspaceFooterProps = {
  error: string
  status: string
  busy?: boolean
  onDismissError(): void
}

export function WorkspaceFooter({ error, status, busy = false, onDismissError }: WorkspaceFooterProps) {
  const scrollRef = useRef<HTMLDivElement>(null)

  if (error) {
    return (
      <footer className="svn-footer svn-footer--error">
        <InlineNotice tone="error" className="svn-footer-alert">
          <AppIcon name="circle-x" size={14} className="svn-footer-alert-icon" />
          <div className="svn-footer-alert-body">
            <div className="svn-footer-alert-scroll" ref={scrollRef} role="alert" title={error}>
              {error}
            </div>
            <VerticalScrollbar scrollRef={scrollRef} ariaLabel={error} />
          </div>
          <Button
            size="sm"
            variant="ghost"
            className="svn-footer-alert-close"
            aria-label={t.closeTab}
            title={t.closeTab}
            onClick={onDismissError}
          >
            <AppIcon name="close" size={13} />
          </Button>
        </InlineNotice>
      </footer>
    )
  }

  return (
    <footer className="svn-footer">
      {busy ? <i className="svn-footer-busy-dot" aria-hidden="true" /> : null}
      <span role="status" title={status}>
        {status}
      </span>
    </footer>
  )
}
