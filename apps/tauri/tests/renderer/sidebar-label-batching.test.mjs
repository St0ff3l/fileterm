import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

test('sidebar label measurements batch layout writes before geometry reads', async () => {
  const events = []
  const frames = []
  const cleanups = []
  const labels = []
  const fonts = { status: 'loaded', ready: Promise.resolve(), addEventListener() {}, removeEventListener() {} }
  const observers = []
  const dataset = {}
  let resize
  const viewport = {
    devicePixelRatio: 1,
    addEventListener: (type, fn) => {
      if (type === 'resize') resize = fn
    },
    removeEventListener() {}
  }
  let index = 0
  const element = () => {
    const id = index++
    const node = {
      firstElementChild: { getBoundingClientRect: () => ({ top: 12 }) },
      style: new Proxy(
        { removeProperty() {} },
        {
          set(target, key, value) {
            events.push(`write:${id}`)
            target[key] = value
            return true
          }
        }
      ),
      parentElement: { querySelector: () => null },
      closest(selector) {
        return selector === 'button, label' && id === 0 ? this.parentElement : null
      },
      getBoundingClientRect: () => {
        events.push(`read:${id}`)
        return { top: 0, height: 20 }
      }
    }
    node.parentElement.getBoundingClientRect = () => ({ ...node.getBoundingClientRect(), bottom: 20 })
    return node
  }
  const react = {
    useRef() {
      const current = element()
      labels.push(current)
      return { current }
    },
    useLayoutEffect: (fn) => cleanups.push(fn())
  }
  const exports = {}
  const metrics = {
    fontBoundingBoxAscent: 40,
    fontBoundingBoxDescent: 16,
    actualBoundingBoxAscent: 36,
    actualBoundingBoxDescent: 12
  }
  const probes = { H: 36, x: 28 }
  const measureText = (text) => (Object.hasOwn(probes, text) ? { actualBoundingBoxAscent: probes[text] } : metrics)
  vm.runInNewContext(
    ts.transpileModule(
      readFileSync(new URL('../../src/renderer/components/common/icon-label/icon-label.tsx', import.meta.url), 'utf8'),
      {
        compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX, target: ts.ScriptTarget.ES2022 }
      }
    ).outputText,
    {
      exports,
      require: (name) => (name === 'react' ? react : { jsx: () => null, jsxs: () => null }),
      window: viewport,
      ResizeObserver: class {
        constructor(callback) {
          observers.push(callback)
        }
        observe() {}
        disconnect() {}
      },
      document: {
        createElement: () => ({ getContext: () => ({ measureText }) }),
        documentElement: { dataset },
        fonts
      },
      getComputedStyle: () => ({
        fontStyle: 'normal',
        fontWeight: '400',
        fontSize: '14px',
        fontFamily: 'sans-serif',
        overflow: 'hidden',
        lineHeight: '20px'
      }),
      MutationObserver: class {
        observe() {}
        disconnect() {}
      },
      requestAnimationFrame: (fn) => {
        frames.push(fn)
        return frames.length
      }
    }
  )
  exports.AlignedLabel({ children: 'First', alignTo: 'button' })
  exports.AlignedLabel({ children: 'Second' })
  observers.forEach((schedule) => schedule())
  assert.equal(frames.length, 1)
  frames.shift()()
  assert.deepEqual(events, [
    'write:0',
    'write:0',
    'write:0',
    'write:1',
    'write:1',
    'write:1',
    'read:0',
    'read:1',
    'write:0',
    'write:1'
  ])
  assert.equal(labels[0].style.transform, 'translateY(1px)', 'use the actual line baseline')
  const remeasure = (text) => {
    labels[0].textContent = text
    observers[0]()
    frames.shift()()
    return labels[0].style.transform
  }
  assert.equal(remeasure('Import Folder'), 'translateY(2px)')
  metrics.actualBoundingBoxDescent = 0
  assert.equal(remeasure('New Folder'), 'translateY(2px)', 'same baseline without a descender')
  probes.H = 33
  probes.x = 23
  assert.equal(remeasure('Copy'), 'translateY(1px)', 'allow for descenders when the Latin baseline falls at 3.5px')
  assert.equal(remeasure('Edit'), 'translateY(1px)', 'keep the matching baseline at a half-pixel tie')
  assert.equal(remeasure('SSH'), 'translateY(3px)', 'uppercase uses the actual glyphs')
  assert.equal(remeasure('Import 连接'), 'translateY(3px)', 'mixed text retains CJK metrics')
  probes.x = 0
  assert.equal(remeasure('New Folder'), 'translateY(3px)', 'fall back when the x-height is unavailable')
  labels[0].textContent = '连接'
  // WebKitGTK can load the CJK fallback without firing a loadingdone event.
  fonts.status = 'loading'
  metrics.actualBoundingBoxAscent = metrics.actualBoundingBoxDescent = 0
  observers[1]()
  frames.shift()()
  assert.equal(labels[1].style.transform, '')
  fonts.status = 'loaded'
  metrics.actualBoundingBoxAscent = 40
  metrics.actualBoundingBoxDescent = 8
  await fonts.ready
  frames.shift()()
  assert.equal(labels[1].style.transform, 'translateY(2px)')
  viewport.devicePixelRatio = 1.25
  metrics.actualBoundingBoxAscent = 50
  metrics.actualBoundingBoxDescent = 10
  resize()
  assert.equal(dataset.buttonDpr, '1.25')
  frames.shift()()
  assert.equal(labels[1].style.transform, 'translateY(2.4px)', 'snap to physical pixels at 125%')
  exports.refreshAlignedLabels({ contains: (node) => node === labels[1] })
  events.length = 0
  frames.shift()()
  assert.deepEqual(
    events.filter((event) => event.startsWith('read:')),
    ['read:1'],
    'remeasure only the opened surface'
  )
  // A 44px button occupies 55 device pixels. Its SVG viewport has to snap both edges.
  const control = labels[0].parentElement
  control.getBoundingClientRect = () => ({ top: 367.6, bottom: 411.6, height: 44 })
  const icon = {
    style: { translate: '' },
    getBBox: () => ({ x: 0, y: 0, width: 24, height: 24 }),
    getScreenCTM: () => ({ b: 0, d: 1, f: 377.6 }),
    getBoundingClientRect: () => ({ top: 368.3999938964844, bottom: 410.79998779296875 })
  }
  control.querySelector = () => icon
  labels[0].firstElementChild.getBoundingClientRect = () => ({ top: 393.5 })
  metrics.actualBoundingBoxAscent = 60
  metrics.actualBoundingBoxDescent = 10
  observers[0]()
  frames.shift()()
  assert.equal(labels[0].style.transform, 'translateY(1.6px)', 'use the painted button center at 125%')
  icon.getScreenCTM = () => ({ b: 0, d: 1, f: 376.8 })
  observers[0]()
  frames.shift()()
  assert.equal(icon.style.translate, '0 0.8px', 'correct an asymmetric icon independently')
  assert.equal(labels[0].style.transform, 'translateY(1.6px)', 'keep text at the button center')
  icon.getScreenCTM = () => ({ b: 0, d: 1, f: 378.000001 })
  observers[0]()
  frames.shift()()
  assert.equal(icon.style.translate, '', 'ignore half-pixel ties and clear the old shift')
  cleanups.forEach((cleanup) => cleanup())
})
