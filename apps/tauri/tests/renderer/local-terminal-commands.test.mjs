import assert from 'node:assert/strict'
import test from 'node:test'
import { renderCommandPreview } from '../../src/renderer/features/commands/command-utils.ts'
import { resolveSelectedTabIds } from '../../src/renderer/features/common/session-send-targets.ts'

test('a local command can only target the current local pane', () => {
  const pane = { id: 'local-pane', sessionType: 'local', paneRootTabId: 'local-tab' }
  const targets = [{ tabId: 'ssh-tab' }, { tabId: 'other-ssh-tab' }]

  assert.deepEqual(resolveSelectedTabIds('current', pane, ['ssh-tab'], targets), ['local-pane'])
  assert.deepEqual(resolveSelectedTabIds('all-ssh', pane, [], targets), [])
  assert.deepEqual(resolveSelectedTabIds('selected-ssh', pane, ['ssh-tab'], targets), [])
  assert.deepEqual(resolveSelectedTabIds('all-ssh', { id: 'ssh-tab', sessionType: 'ssh' }, [], targets), [
    'ssh-tab',
    'other-ssh-tab'
  ])
})

test('a local preview substitutes sparse parameters literally and leaves relative paths for the shell', () => {
  const command = "Get-Item -LiteralPath '[p#3]'; Write-Output '[p#1] [p#2] [p#3]'"
  const values = { 1: '$& [p#3]', 3: '.\\report with spaces.txt' }

  assert.equal(
    renderCommandPreview(command, values, false),
    "Get-Item -LiteralPath '.\\report with spaces.txt'; Write-Output '$& [p#3]  .\\report with spaces.txt'"
  )
  assert.match(renderCommandPreview(command, values, true), /\[p#2\]/)
})
