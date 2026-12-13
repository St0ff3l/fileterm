import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const root = new URL('../../', import.meta.url)
const read = (name) => readFileSync(new URL(name, root))

test('the packaged and web icons use white Liquid Glass regardless of the current theme', () => {
  const master = 'icons/app/shared/glass-light-1024.png'
  for (const config of ['tauri.conf.json', 'tauri.linux.conf.json', 'tauri.release.linux.conf.json']) {
    const { icon } = JSON.parse(read('src-tauri/' + config)).bundle
    assert.ok(icon.includes(master), config)
    if (config === 'tauri.conf.json') assert.ok(icon.includes('icons/app/windows/glass-light.ico'))
  }
  assert.deepEqual(read('public/icon.png'), read('src-tauri/icons/app/shared/glass-light-512.png'))
})
