import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const exports = {}
vm.runInNewContext(
  ts.transpileModule(
    readFileSync(new URL('../../src/renderer/features/host-tools/host-tools-model.ts', import.meta.url), 'utf8'),
    { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } }
  ).outputText,
  { exports }
)

const { parseToolRows, containerRecords, rememberHostToolList } = exports

test('host tools preserve service descriptions and process command arguments', () => {
  const [service] = parseToolRows('services', 'sshd.service loaded active running OpenSSH  server daemon\r\n')
  assert.equal(service.id, 'sshd.service')
  assert.equal(service.summary, 'active · running')
  assert.equal(service.fields.find(([key]) => key === 'description')[1], 'OpenSSH  server daemon')

  const [process] = parseToolRows(
    'processes',
    'PID PPID USER %CPU %MEM ELAPSED STAT COMMAND\n 123 1 root 14.5 0.1 01:01 S /bin/server --name two words\n'
  )
  assert.equal(process.id, '123')
  assert.equal(process.cpu, 14.5)
  assert.equal(process.name, '/bin/server --name two words')
})

test('container list and stats use the full container id to match data', () => {
  const id = 'a'.repeat(64)
  const [container] = parseToolRows(
    'containers',
    JSON.stringify({ ID: id, Names: 'web', Image: 'nginx', Status: 'Up 1 minute (healthy)', Ports: '80/tcp' })
  )
  const [stats] = containerRecords(JSON.stringify({ ID: id, CPUPerc: '1.2%', MemUsage: '2MiB / 4MiB' }))
  assert.equal(container.id, stats.ID)
  assert.equal(container.summary, 'Up 1 minute (healthy)')
})

test('tmux uses numeric session identifiers separately from display names', () => {
  const rows = parseToolRows('tmux', '$12 2 1 name  with spaces\nnot-a-session 2 1 ignored\n')
  assert.equal(rows.length, 1)
  assert.equal(rows[0].id, '$12')
  assert.equal(rows[0].name, 'name  with spaces')
})

test('the list cache retains recent results without accumulating old SSH revisions', () => {
  const cache = new Map()
  const snapshot = { rows: [], stats: {}, error: '', statsError: '', truncated: false }
  for (let index = 0; index < 24; index++) rememberHostToolList(cache, `ssh:${index}:containers`, snapshot)
  const updated = { ...snapshot, nextPollAt: 5000 }
  rememberHostToolList(cache, 'ssh:0:containers', updated)
  rememberHostToolList(cache, 'ssh:24:containers', snapshot)
  assert.equal(cache.size, 24)
  assert.equal(cache.get('ssh:0:containers'), updated)
  assert.equal(cache.has('ssh:1:containers'), false)
})
