import assert from 'node:assert/strict'
import test from 'node:test'
import { CommandHistoryWriter } from '../../src/renderer/features/terminal/command-history-writer.ts'

const entry = (command) => ({ command, createdAt: 1 })

test('two editors cannot overwrite a newer history with an old snapshot', async () => {
  let stored = []
  const api = {
    async getTerminalCommandHistory() {
      return structuredClone(stored)
    },
    async compareAndSetTerminalCommandHistory(_profile, expected, next) {
      if (JSON.stringify(stored) !== JSON.stringify(expected)) return false
      stored = structuredClone(next)
      return true
    }
  }
  const first = new CommandHistoryWriter()
  const second = new CommandHistoryWriter()
  assert.equal((await first.save(api, 'p', [], [entry('first')])).saved, true)
  assert.deepEqual(await second.save(api, 'p', [], [entry('old')]), { saved: false, current: [entry('first')] })
  assert.deepEqual(stored, [entry('first')])
})

test('queued writes wait in order and a rejected write does not block later writes', async () => {
  const calls = []
  let finish
  const api = {
    async getTerminalCommandHistory() {
      return []
    },
    compareAndSetTerminalCommandHistory(_profile, _expected, next) {
      calls.push(next[0].command)
      return calls.length === 1
        ? new Promise((_, reject) => {
            finish = reject
          })
        : Promise.resolve(true)
    }
  }
  const writer = new CommandHistoryWriter()
  const first = writer.save(api, 'p', [], [entry('first')])
  const second = writer.save(api, 'p', [], [entry('second')])
  await Promise.resolve()
  assert.deepEqual(calls, ['first'])
  finish(new Error('disk'))
  await assert.rejects(first, /disk/)
  assert.equal((await second).saved, true)
  assert.deepEqual(calls, ['first', 'second'])
})

test('a later optimistic change is checked only after the first save commits', async () => {
  let stored = []
  let release
  let calls = 0
  const api = {
    async getTerminalCommandHistory() {
      return structuredClone(stored)
    },
    async compareAndSetTerminalCommandHistory(_profile, expected, next) {
      calls += 1
      if (calls === 1)
        await new Promise((resolve) => {
          release = resolve
        })
      if (JSON.stringify(stored) !== JSON.stringify(expected)) return false
      stored = structuredClone(next)
      return true
    }
  }
  const writer = new CommandHistoryWriter()
  const first = writer.save(api, 'p', [], [entry('one')])
  const second = writer.save(api, 'p', [entry('one')], [entry('two'), entry('one')])
  await Promise.resolve()
  assert.equal(calls, 1)
  release()
  assert.equal((await first).saved, true)
  assert.equal((await second).saved, true)
  assert.deepEqual(stored, [entry('two'), entry('one')])
})
