import type { UpdateRoutes } from '@fileterm/core'

const defaultAccelerators = ['https://gh-proxy.com']

export function availableRoutes(prefs: UpdateRoutes) {
  return ['github', ...(prefs.builtins ?? defaultAccelerators), ...prefs.custom]
}

export const routeLabel = (route: string) => (route === 'github' ? 'GitHub' : route.replace(/^https:\/\//, ''))

export function addRoute(prefs: UpdateRoutes, input: string): UpdateRoutes | 'invalid' | 'duplicate' | 'limit' {
  const raw = input.trim()
  if (
    !/^https:\/\/[^/]/i.test(raw) ||
    raw.length > 256 ||
    /[%?#@\\\s]/.test(raw) ||
    raw.slice(8).includes('://') ||
    raw.split('/').some((s) => s === '.' || s === '..')
  )
    return 'invalid'
  let url: URL
  try {
    url = new URL(raw)
  } catch {
    return 'invalid'
  }
  const host = url.hostname
  if (
    !host.includes('.') ||
    host.endsWith('.') ||
    host.endsWith('.localhost') ||
    host.endsWith('.local') ||
    /^[\d.]+$/.test(host) ||
    host.startsWith('[') ||
    ['github.com', 'api.github.com'].includes(host) ||
    url.pathname.includes('%') ||
    url.pathname.includes('//')
  )
    return 'invalid'
  const route = url.href.replace(/\/$/, '')
  if (availableRoutes(prefs).includes(route)) return 'duplicate'
  if (defaultAccelerators.includes(route)) {
    return { ...prefs, builtins: [...(prefs.builtins ?? defaultAccelerators), route] }
  }
  if (prefs.custom.length >= 12) return 'limit'
  return { ...prefs, custom: [...prefs.custom, route] }
}

export function removeRoute(prefs: UpdateRoutes, route: string): UpdateRoutes {
  if (route === 'github') return prefs
  return {
    selected: prefs.selected === route ? 'auto' : prefs.selected,
    builtins: (prefs.builtins ?? defaultAccelerators).filter((item) => item !== route),
    custom: prefs.custom.filter((item) => item !== route)
  }
}
