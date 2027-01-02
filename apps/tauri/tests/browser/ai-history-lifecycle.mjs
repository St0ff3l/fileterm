/* global window */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-ai-history-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useAiCopilot} from './apps/tauri/src/renderer/features/ai/use-ai-copilot'
const conversation=id=>({id,title:id,providerId:'provider',createdAt:'1',updatedAt:'1',messageCount:1,messages:[{id:'message',role:'user',content:id,createdAt:'1'}]})
window.conversation=conversation;window.reads=[];window.deletes=[]
window.fileterm={listAiProviders:async()=>[{id:'provider',name:'Fixture',kind:'openai',baseUrl:'https://fixture.invalid',usable:true,isDefault:true,model:'test'}],listAiConversations:async()=>['a','b'].map(conversation),
 getAiCopilotModeState:async()=>({mode:'pure-conversation'}),getUiStateItem:async()=>null,setUiStateItem:async()=>{},
 onActionApprovalRequest:()=>()=>{},resolveActionApproval:async()=>{},
 getAiConversation:id=>new Promise((resolve,reject)=>window.reads.push({id,resolve,reject})),
 deleteAiMessage:input=>new Promise((resolve,reject)=>window.deletes.push({input,resolve,reject})),
 deleteAiConversation:async()=>{},startAiChat:()=>new Promise(()=>{})}
function App(){const ai=useAiCopilot();window.ai=ai;return <output>{JSON.stringify({id:ai.conversation?.id??null,loading:ai.isLoading,error:ai.errorMessage})}</output>}
createRoot(document.getElementById('root')).render(<App/>)
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'import.meta.env.DEV': 'false', 'process.env.NODE_ENV': JSON.stringify('production') },
    loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.ai && !window.ai.isLoading)
    await page.evaluate(() => {
      void window.ai.loadConversation('a')
      void window.ai.loadConversation('b')
    })
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => window.reads[1].resolve(window.conversation('b')))
    await page.waitForFunction(() => window.ai.conversation?.id === 'b')
    await page.evaluate(() => window.reads[0].resolve(window.conversation('a')))
    await page.waitForTimeout(80)
    assert.equal(
      await page.evaluate(() => window.ai.conversation?.id),
      'b',
      'older history read cannot replace newer selection'
    )
    await page.evaluate(() => {
      void window.ai.loadConversation('a')
      window.ai.newChat()
    })
    await page.waitForFunction(() => window.reads.length === 3 && window.ai.conversation === null)
    await page.evaluate(() => window.reads[2].resolve(window.conversation('a')))
    await page.waitForTimeout(50)
    assert.equal(await page.evaluate(() => window.ai.conversation), null, 'new chat invalidates pending history')
    await page.evaluate(() => {
      void window.ai.loadConversation('a')
    })
    await page.waitForFunction(() => window.reads.length === 4)
    await page.evaluate(() => window.reads[3].resolve(window.conversation('a')))
    await page.waitForFunction(() => window.ai.conversation?.id === 'a')
    await page.evaluate(() => {
      void window.ai.deleteMessage('a', 'message')
      void window.ai.loadConversation('b')
    })
    await page.waitForFunction(() => window.reads.length === 5 && window.deletes.length === 1)
    await page.evaluate(() => window.reads[4].resolve(window.conversation('b')))
    await page.waitForFunction(() => window.ai.conversation?.id === 'b')
    await page.evaluate(() => window.deletes[0].resolve({ ...window.conversation('a'), messageCount: 0, messages: [] }))
    await page.waitForFunction(() => window.ai.conversations.find((item) => item.id === 'a')?.messageCount === 0)
    assert.equal(
      await page.evaluate(() => window.ai.conversation?.id),
      'b',
      'late message deletion cannot switch conversations'
    )
    await page.evaluate(() => {
      void window.ai.loadConversation('a')
      void window.ai.loadConversation('b')
    })
    await page.waitForFunction(() => window.reads.length === 7)
    await page.evaluate(() => window.reads[6].resolve(window.conversation('b')))
    await page.waitForTimeout(30)
    await page.evaluate(() => window.reads[5].reject(new Error('old history error')))
    await page.waitForTimeout(50)
    assert.equal(
      await page.evaluate(() => window.ai.errorMessage),
      null,
      'old read error cannot replace current feedback'
    )
    await page.evaluate(() => {
      void window.ai.loadConversation('a')
    })
    await page.waitForFunction(() => window.reads.length === 8)
    await page.evaluate(async () => {
      await window.ai.deleteConversation('a')
      window.reads[7].resolve(window.conversation('a'))
    })
    await page.waitForTimeout(50)
    assert.equal(
      await page.evaluate(() => window.ai.conversation?.id),
      'b',
      'deleted conversation cannot reappear from old read'
    )
    assert.equal(await page.evaluate(() => window.ai.conversations.some((item) => item.id === 'a')), false)
    await page.evaluate(() => {
      void window.ai.deleteMessage('b', 'message')
      void window.ai.loadConversation('a')
    })
    await page.waitForFunction(() => window.reads.length === 9 && window.deletes.length === 2)
    await page.evaluate(() => {
      void window.ai.sendMessage('hello')
    })
    await page.waitForFunction(() => window.ai.isStreaming)
    const summaryBefore = await page.evaluate(() => window.ai.conversations.find((item) => item.id === 'b'))
    await page.evaluate(() => {
      window.reads[8].resolve(window.conversation('a'))
      window.deletes[1].resolve({ ...window.conversation('b'), messageCount: 0, messages: [] })
    })
    await page.waitForTimeout(50)
    assert.deepEqual(
      await page.evaluate(() => window.ai.conversations.find((item) => item.id === 'b')),
      summaryBefore,
      'stale deletion cannot roll back streaming summary'
    )
    assert.equal(
      await page.evaluate(() => window.ai.conversation?.id),
      'b',
      'late history must not change the active generation'
    )
    assert.ok(await page.evaluate(() => window.ai.conversation.messages.some((item) => item.content === 'hello')))
    assert.deepEqual(errors, [])
    const again = await browser.newPage()
    await again.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await again.goto('https://fixture.test/')
    await again.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await again.waitForFunction(() => window.ai && !window.ai.isLoading)
    await again.evaluate(() => void window.ai.loadConversation('a'))
    await again.waitForFunction(() => window.reads.length === 1)
    await again.evaluate(() => window.reads[0].resolve(window.conversation('a')))
    await again.waitForFunction(() => window.ai.conversation?.id === 'a')
    await again.evaluate(() => {
      void window.ai.deleteMessage('a', 'message')
      void window.ai.loadConversation('b')
    })
    await again.waitForFunction(() => window.reads.length === 2 && window.deletes.length === 1)
    await again.evaluate(() => window.reads[1].resolve(window.conversation('b')))
    await again.waitForFunction(() => window.ai.conversation?.id === 'b')
    await again.evaluate(() => void window.ai.loadConversation('a'))
    await again.waitForFunction(() => window.reads.length === 3)
    await again.evaluate(() => {
      const c = window.conversation('a')
      window.reads[2].resolve({
        ...c,
        messageCount: 2,
        messages: [...c.messages, { id: 'newer', role: 'user', content: 'newer', createdAt: '2' }]
      })
    })
    await again.waitForFunction(() => window.ai.conversation?.id === 'a')
    await again.evaluate(() =>
      window.deletes[0].resolve({ ...window.conversation('a'), messageCount: 0, messages: [] })
    )
    await again.waitForTimeout(100)
    assert.equal(
      await again.evaluate(() => window.ai.conversation.messages.length),
      1,
      'returning to a conversation before its message deletion completes removes only the deleted message'
    )
    assert.equal(
      await again.evaluate(() => window.ai.conversation.messages[0].id),
      'newer',
      'later messages survive a late deletion'
    )
    assert.equal(await again.evaluate(() => window.ai.conversation.messageCount), 1)
    await again.evaluate(() => void window.ai.loadConversation('a'))
    await again.waitForFunction(() => window.reads.length === 4)
    await again.evaluate(() => window.reads[3].resolve(window.conversation('a')))
    await again.waitForFunction(() => window.ai.conversation.messages[0]?.id === 'message')
    await again.evaluate(() => {
      void window.ai.deleteMessage('a', 'message')
      void window.ai.loadConversation('b')
    })
    await again.waitForFunction(() => window.reads.length === 5 && window.deletes.length === 2)
    await again.evaluate(() => window.reads[4].resolve(window.conversation('b')))
    await again.waitForFunction(() => window.ai.conversation?.id === 'b')
    await again.evaluate(() => void window.ai.loadConversation('a'))
    await again.waitForFunction(() => window.reads.length === 6)
    await again.evaluate(() =>
      window.deletes[1].resolve({ ...window.conversation('a'), messageCount: 0, messages: [] })
    )
    await again.waitForFunction(() => window.reads.length === 7)
    await again.evaluate(() => window.reads[5].resolve(window.conversation('a')))
    await again.evaluate(() => window.reads[6].resolve({ ...window.conversation('a'), messageCount: 0, messages: [] }))
    await again.waitForFunction(
      () => window.ai.conversation?.id === 'a' && window.ai.conversation.messages.length === 0
    )
    await again.close()
    console.log('Passed: AI history selection, deletion, new chat and streaming races.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
