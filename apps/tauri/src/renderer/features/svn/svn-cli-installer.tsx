import { useEffect, useState } from 'react'
import type { SvnCliStatus } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import './svn-cli-installer.css'

export function SvnCliInstaller({ missing = false }: { missing?: boolean }) {
  const [manager, setManager] = useState<SvnCliStatus>()
  const [state, setState] = useState<'idle' | 'busy' | 'failed' | 'ready'>('idle')
  const api = window.fileterm
  useEffect(() => {
    if (!api?.svnCli || api.platform === 'browser') return
    let live = true
    void api.svnCli(false).then(
      (status) => {
        if (live) setManager(status)
      },
      () => {
        if (live) setManager('manual')
      }
    )
    return () => {
      live = false
    }
  }, [api])
  if (!api || !manager) return null
  if (manager === 'installed') return missing ? <div role="status">{t.svnCliReady}</div> : null
  if (manager === 'manual')
    return <div role="status">{api.platform === 'win32' ? t.svnInstallWindows : t.svnCliManual}</div>
  if (state === 'ready') return <div role="status">{t.svnCliReady}</div>
  const source = manager === 'WinGet' ? 'Slik SVN (WinGet)' : manager
  return (
    <div className={missing ? 'svn-cli-installer svn-cli-missing' : 'svn-cli-installer'}>
      {missing && <div role="status">{t.svnCliMissing}</div>}
      <Button
        size="sm"
        loading={state === 'busy'}
        disabled={state === 'busy'}
        onClick={async () => {
          setState('busy')
          try {
            const result = await api.svnCli(true)
            setState(result === 'installed' ? 'ready' : 'failed')
          } catch {
            setState('failed')
          }
        }}
      >
        {`${t.svnCliInstall} · ${source}`}
      </Button>
      {state === 'failed' && <span role="alert">{t.svnCliFailed}</span>}
    </div>
  )
}
