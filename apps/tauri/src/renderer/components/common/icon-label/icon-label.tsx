import { useLayoutEffect, useRef } from 'react'
import './icon-label.css'

type Label = {
  element: HTMLElement
  baseline: Element
  alignTo: 'icon' | 'button' | 'field' | 'line'
  control?: Element | null
  shiftedIcon?: SVGSVGElement
}
const mounted = new Set<Label>()
const pending = new Set<Label>()
let measurementFrame = 0
let scale = 0
let rootObserver: MutationObserver

function schedule(label: Label) {
  pending.add(label)
  if (!measurementFrame) measurementFrame = requestAnimationFrame(measureLabels)
}

function scheduleAll() {
  mounted.forEach(schedule)
}

export function refreshAlignedLabels(surface: Element) {
  mounted.forEach((label) => {
    if (surface.contains(label.element)) schedule(label)
  })
}

function checkScale() {
  const next = window.devicePixelRatio || 1
  // WebKitGTK's resolution media query can ignore WebView zoom.
  if (scale !== next) {
    scale = next
    document.documentElement.dataset.buttonDpr = String(scale)
    scheduleAll()
  }
}

function readMetrics({ element, alignTo }: Label, context: CanvasRenderingContext2D) {
  const style = getComputedStyle(element)
  // Measure at quarter-device-pixel precision before snapping the baseline once.
  const sampleScale = scale * 4
  const size = Number.parseFloat(style.fontSize) * sampleScale
  context.font = `${style.fontStyle} ${style.fontWeight} ${size}px ${style.fontFamily}`
  const text = element.textContent ?? ''
  const metrics = context.measureText(text)
  const ascent = metrics.actualBoundingBoxAscent
  const descent = metrics.actualBoundingBoxDescent
  if (!Number.isFinite(ascent + descent) || ascent + descent <= 0) return null

  const lineHeight = Number.parseFloat(style.lineHeight) * sampleScale
  const fontHeight = metrics.fontBoundingBoxAscent + metrics.fontBoundingBoxDescent
  let center = (ascent - descent) / (2 * sampleScale)
  let latinBaseline = false
  // Average cap height and x-height so descenders don't raise "Import Folder" above "New Folder".
  // Standalone values and key combinations can mix capitals, digits and symbols.
  const shareBaseline = alignTo !== 'field' && element.tagName !== 'KBD'
  if (shareBaseline && /[a-z]/.test(text) && /^[\p{Script=Latin}\p{M}\p{P}\p{N}\p{Zs}+]+$/u.test(text)) {
    const capHeight = context.measureText('H').actualBoundingBoxAscent
    const xHeight = context.measureText('x').actualBoundingBoxAscent
    if (capHeight > 0 && xHeight > 0) {
      center = (capHeight + xHeight) / (4 * sampleScale)
      latinBaseline = true
    }
  }
  if (style.overflow !== 'hidden' || !Number.isFinite(lineHeight) || !(fontHeight > 0)) {
    return { center, latinBaseline, top: '', bottom: '' }
  }
  // Leave room for antialiasing on labels clipped horizontally for ellipsis.
  const leading = (lineHeight - fontHeight) / 2
  const padding = (extra: number) => `${1 + Math.ceil(Math.max(0, extra - leading) / sampleScale)}px`
  return {
    center,
    latinBaseline,
    top: padding(ascent - metrics.fontBoundingBoxAscent),
    bottom: padding(descent - metrics.fontBoundingBoxDescent)
  }
}

// Match the renderer's float precision at half-pixel boundaries under fractional scaling.
function devicePixel(y: number, preferUpperPixel = false) {
  const pixels = Math.fround(y * scale)
  return preferUpperPixel ? Math.ceil(pixels - 0.5) : Math.round(pixels)
}

function paintedCenter(rect: DOMRect) {
  return (devicePixel(rect.top) + devicePixel(rect.bottom)) / (2 * scale)
}

function alignment({ element, alignTo, control }: Label) {
  const container = alignTo === 'icon' ? element.parentElement : control
  const icon = container?.querySelector('svg')
  const box = icon?.getBBox()
  const matrix = icon?.getScreenCTM()
  const rect = (control ?? element).getBoundingClientRect()
  const center = control ? paintedCenter(rect) : rect.top + rect.height / 2
  if (!icon || !box?.width || !box.height || !matrix || !rect.height) return { center }

  const outline = matrix.b * (box.x + box.width / 2) + matrix.d * (box.y + box.height / 2) + matrix.f
  if (alignTo === 'icon') return { center: outline }

  // A pencil or another asymmetric glyph must not pull the label off the button's center.
  const viewport = icon.getBoundingClientRect()
  const iconCenter = paintedCenter(viewport) + (outline - (viewport.top + viewport.bottom) / 2)
  // Do not flip an equally close icon to the other side due to SVG matrix rounding.
  const delta = Math.round((center - iconCenter) * scale * 64) / 64
  const shift = Math.abs(delta) <= 0.5 ? 0 : Math.round(delta) / scale
  return { center, icon, shift }
}

function clearIconShift(label: Label) {
  if (!label.shiftedIcon) return
  label.shiftedIcon.style.translate = ''
  label.shiftedIcon = undefined
}

function measureLabels() {
  measurementFrame = 0
  const labels = [...pending]
  pending.clear()
  if (!labels.length) return
  const context = document.createElement('canvas').getContext('2d')
  if (!context) return
  const metrics = labels.map((label) => readMetrics(label, context))
  // WebKitGTK can report empty CJK bounds without dispatching loadingdone.
  if (document.fonts.status === 'loading') void document.fonts.ready.then(scheduleAll)

  // Batch writes before reading geometry so labels share a single layout pass.
  labels.forEach((label, index) => {
    clearIconShift(label)
    const { element } = label
    element.style.transform = ''
    element.style.paddingBlockStart = metrics[index]?.top ?? ''
    element.style.paddingBlockEnd = metrics[index]?.bottom ?? ''
  })
  const offsets = labels.map((label, index) => {
    const ink = metrics[index]
    if (!ink) return null
    const { center, icon, shift } = alignment(label)
    // The zero-size inline block follows the DOM baseline after line-height rounding.
    const actual = devicePixel(label.baseline.getBoundingClientRect().top)
    // On an exact half-pixel tie, keep space below the shared Latin baseline for descenders.
    const target = devicePixel(center + ink.center, ink.latinBaseline)
    return { offset: (target - actual) / scale, icon, shift }
  })
  offsets.forEach((result, index) => {
    if (!result) return
    const { offset, icon, shift } = result
    const label = labels[index]
    if (offset && Number.isFinite(offset)) label.element.style.transform = `translateY(${offset}px)`
    if (icon && shift && Number.isFinite(shift) && !icon.style.translate) {
      icon.style.translate = `0 ${shift}px`
      label.shiftedIcon = icon
    }
  })
}

type LabelProps = { children: string | number; className?: string; title?: string }

export function SidebarAlignedLabel(props: LabelProps) {
  return <AlignedLabel {...props} alignTo="icon" />
}

export function AlignedLabel({
  children,
  className,
  title,
  as: Tag = 'span',
  alignTo = 'line'
}: LabelProps & { as?: 'span' | 'strong' | 'small' | 'kbd'; alignTo?: Label['alignTo'] }) {
  const ref = useRef<HTMLSpanElement>(null)

  useLayoutEffect(() => {
    const element = ref.current
    const baseline = element?.firstElementChild
    if (!element || !baseline) return
    const control = alignTo === 'button' || alignTo === 'field' ? element.closest('button, label') : null
    const label = { element, baseline, alignTo, control }
    if (!mounted.size) {
      checkScale()
      rootObserver = new MutationObserver(scheduleAll)
      rootObserver.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ['style', 'class', 'lang', 'data-theme']
      })
      window.addEventListener('resize', checkScale)
      window.visualViewport?.addEventListener('resize', checkScale)
      document.fonts.addEventListener('loadingdone', scheduleAll)
      document.fonts.addEventListener('loadingerror', scheduleAll)
    }
    mounted.add(label)
    const update = () => schedule(label)
    const resize = new ResizeObserver(update)
    resize.observe(element)
    if (control) resize.observe(control)
    const observer = new MutationObserver(update)
    const parent = control ?? element.parentElement
    if (parent)
      observer.observe(parent, {
        attributes: true,
        attributeFilter: ['class', 'aria-selected', 'aria-pressed', 'aria-checked', 'aria-expanded', 'disabled'],
        childList: true,
        subtree: true
      })
    const sidebar = element.closest('aside')
    if (sidebar) observer.observe(sidebar, { attributes: true, attributeFilter: ['class'] })
    return () => {
      clearIconShift(label)
      pending.delete(label)
      mounted.delete(label)
      resize.disconnect()
      observer.disconnect()
      if (!mounted.size) {
        rootObserver.disconnect()
        window.removeEventListener('resize', checkScale)
        window.visualViewport?.removeEventListener('resize', checkScale)
        document.fonts.removeEventListener('loadingdone', scheduleAll)
        document.fonts.removeEventListener('loadingerror', scheduleAll)
      }
    }
  }, [children, className, Tag, alignTo])

  return (
    <Tag className={className} ref={ref} title={title} data-aligned-label={alignTo}>
      <i aria-hidden="true" style={{ display: 'inline-block', width: 0, height: 0, verticalAlign: 'baseline' }} />
      {children}
    </Tag>
  )
}
