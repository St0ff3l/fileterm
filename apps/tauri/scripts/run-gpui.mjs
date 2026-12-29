import { spawnSync } from 'node:child_process'
import path from 'node:path'

if (process.platform === 'win32' && process.env.LOCALAPPDATA) {
  const nasm = path.join(process.env.LOCALAPPDATA, 'bin', 'NASM')
  process.env.PATH = [process.env.PATH, nasm].join(path.delimiter)
}

const [command, ...args] = process.argv.slice(2)
const result = spawnSync('cargo', [command, '--locked', ...args], {
  cwd: new URL('../gpui/', import.meta.url),
  stdio: 'inherit'
})
if (result.error) throw result.error
process.exitCode = result.status ?? 1
