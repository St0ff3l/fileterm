/** CSS minification can rewrite 180ms as .18s. Web Animations and timers need milliseconds. */
export function motionDurationMs(style: CSSStyleDeclaration, token: string, fallback: number) {
  const match = /^(\d*\.?\d+)(ms|s)$/.exec(style.getPropertyValue(token).trim().toLowerCase())
  if (!match) return fallback
  const duration = Number(match[1]) * (match[2] === 's' ? 1000 : 1)
  return Number.isFinite(duration) ? duration : fallback
}
