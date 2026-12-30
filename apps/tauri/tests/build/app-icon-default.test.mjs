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
  assert.deepEqual(read('public/icon.png'), read('../../assets/platform/icons/app/shared/glass-light-512.png'))
})

test('bundler inputs match the runtime icons, desktop entries and portable updater key', () => {
  for (const name of [
    'icons/app/shared/glass-light-1024.png',
    'icons/app/windows/glass-light.ico',
    'icons/app/linux/32x32.png',
    'icons/app/linux/128x128.png',
    'icons/app/linux/128x128@2x.png'
  ]) {
    assert.ok(read('src-tauri/' + name).equals(read('../../assets/platform/' + name)), name)
  }
  const text = (name) => read(name).toString('utf8').replaceAll('\r\n', '\n')
  for (const name of ['linux/FileTerm.desktop', 'linux/com.fileterm.desktop.desktop']) {
    assert.equal(text('src-tauri/' + name), text('../../assets/platform/' + name), name)
  }
  const windows = JSON.parse(text('src-tauri/tauri.windows.conf.json'))
  assert.equal(text('../../assets/platform/updater.pub').trim(), windows.plugins.updater.pubkey)
})
