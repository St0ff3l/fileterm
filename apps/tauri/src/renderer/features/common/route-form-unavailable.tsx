import { Button } from '../../components/common/button/button'
import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { t } from '../../i18n'

export function RouteFormUnavailable({
  message,
  onClose,
  onRetry
}: {
  message: string
  onClose(): void
  onRetry?(): void
}) {
  return (
    <div className="connection-form-window">
      <InlineNotice role="alert" tone="error">
        {message}
      </InlineNotice>
      {onRetry ? <Button onClick={onRetry}>{t.routeFormRetry}</Button> : null}
      <Button onClick={onClose}>{t.cancel}</Button>
    </div>
  )
}
