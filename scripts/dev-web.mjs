import { spawn } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const npm = process.platform === 'win32' ? 'npm.cmd' : 'npm'
const children = new Set()
let shuttingDown = false
let exitCode = 0

function stop(code) {
  if (shuttingDown) return
  shuttingDown = true
  exitCode = code
  for (const child of children) {
    if (child.exitCode === null && child.signalCode === null) child.kill('SIGINT')
  }
  if (children.size === 0) process.exitCode = exitCode
}

function start(label, command, args) {
  const child = spawn(command, args, {
    cwd: repoRoot,
    env: process.env,
    shell: process.platform === 'win32',
    stdio: 'inherit'
  })
  children.add(child)
  child.once('error', (error) => {
    console.error(`[FileTerm] Failed to start ${label}: ${error.message}`)
    stop(1)
  })
  child.once('close', (code, signal) => {
    children.delete(child)
    if (!shuttingDown) {
      console.error(`[FileTerm] ${label} exited${signal ? ` after ${signal}` : ` with code ${code ?? 1}`}`)
      stop(code ?? 1)
    }
    if (shuttingDown && children.size === 0) process.exitCode = exitCode
  })
}

process.once('SIGINT', () => stop(0))
process.once('SIGTERM', () => stop(0))

console.log('[FileTerm] Starting Web backend and renderer')
start('Web backend', 'cargo', [
  'run',
  '--manifest-path',
  'apps/tauri/src-tauri/Cargo.toml',
  '--no-default-features',
  '--features',
  'web',
  '--bin',
  'fileterm-web'
])
start('Vite renderer', npm, ['run', 'dev:renderer', '-w', '@fileterm/tauri', '--', ...process.argv.slice(2)])
