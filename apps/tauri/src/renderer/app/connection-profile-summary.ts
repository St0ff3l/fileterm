import type { ConnectionProfile } from '@fileterm/core'

export function connectionProfileSummary(profile: ConnectionProfile, includePort = false): string {
  if (profile.type === 'svn') return profile.remotePath
  if (profile.type !== 'serial') return `${profile.username}@${profile.host}${includePort ? ':' + profile.port : ''}`
  const parity = { none: 'N', odd: 'O', even: 'E', mark: 'M', space: 'S' }[profile.parity ?? 'none']
  return `${profile.devicePath} · ${profile.baudRate ?? 115200} baud · ${profile.dataBits ?? 8}${parity}${profile.stopBits ?? 1}`
}
