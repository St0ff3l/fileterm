import type { ConnectionProfile } from '@fileterm/core'

// Decode UTF-8 and spaces once, leaving escaped separators and literal percent signs intact.
export function displaySvnAddress(address: string) {
  return address.replace(/(?:%[89a-f][0-9a-f])+|%20/gi, (part) => {
    try {
      const text = decodeURIComponent(part)
      return /[\u0080-\u009f\u202a-\u202e\u2066-\u2069]/u.test(text) ? part : text
    } catch {
      return part
    }
  })
}

export function connectionProfileSummary(profile: ConnectionProfile, includePort = false): string {
  if (profile.type === 'svn') return displaySvnAddress(profile.remotePath)
  if (profile.type !== 'serial') return `${profile.username}@${profile.host}${includePort ? ':' + profile.port : ''}`
  const parity = { none: 'N', odd: 'O', even: 'E', mark: 'M', space: 'S' }[profile.parity ?? 'none']
  return `${profile.devicePath} · ${profile.baudRate ?? 115200} baud · ${profile.dataBits ?? 8}${parity}${profile.stopBits ?? 1}`
}
