import { spawnSync } from 'node:child_process'
import path from 'node:path'

if (process.platform === 'win32' && process.env.LOCALAPPDATA) {
  const nasm = path.join(process.env.LOCALAPPDATA, 'bin', 'NASM')
  process.env.PATH = [process.env.PATH, nasm].join(path.delimiter)
}

const [command, ...args] = process.argv.slice(2)
const specs = spawnSync(process.execPath, ['scripts/sync-completion-specs.mjs'], {
  cwd: new URL('../../tauri/', import.meta.url),
  stdio: 'inherit'
})
if (specs.error) throw specs.error
if (specs.status !== 0) process.exit(specs.status ?? 1)

const result = spawnSync('cargo', [command, '--locked', ...args], {
  cwd: new URL('../', import.meta.url),
  stdio: 'inherit'
})
if (result.error) throw result.error
process.exitCode = result.status ?? 1
