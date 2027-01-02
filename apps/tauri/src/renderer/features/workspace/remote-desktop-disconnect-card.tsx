import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'

export function RemoteDesktopDisconnectCard({ title, detail }: { title: string; detail: string }) {
  return (
    <InlineNotice tone="error" className="remote-desktop-status is-disconnected" role="alert">
      <div className="remote-desktop-disconnect-card">
        <MaterialIcon name="error" className="remote-desktop-disconnect-icon" />
        <div className="remote-desktop-disconnect-copy">
          <strong>{title}</strong>
          <p>{detail}</p>
        </div>
      </div>
    </InlineNotice>
  )
}
