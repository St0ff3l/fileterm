import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ProxyProfile, TestProxyProfileInput } from '@fileterm/core'

type TestResult = { success: boolean; latencyMs?: number; error?: string }
type TestEntry = { proxy: ProxyProfile; testing: boolean; success?: boolean; latencyMs?: number }

function sameProxy(a: ProxyProfile, b: ProxyProfile) {
  return (
    a.id === b.id &&
    a.type === b.type &&
    a.host === b.host &&
    a.port === b.port &&
    a.username === b.username &&
    a.hasPassword === b.hasPassword &&
    a.createdAt === b.createdAt &&
    a.updatedAt === b.updatedAt
  )
}

export function useProxyTestStates(
  proxies: ProxyProfile[],
  testProxy: (input: TestProxyProfileInput) => Promise<TestResult>
) {
  const entries = useRef(new Map<string, TestEntry>())
  const [testStates, setTestStates] = useState<Record<string, TestEntry>>({})

  useLayoutEffect(() => {
    let changed = false
    for (const [id, entry] of entries.current) {
      const current = proxies.find((proxy) => proxy.id === id)
      if (!current || !sameProxy(entry.proxy, current)) {
        entries.current.delete(id)
        changed = true
      }
    }
    if (changed) setTestStates(Object.fromEntries(entries.current))
  }, [proxies])

  useEffect(() => () => entries.current.clear(), [])

  const handleTestProxy = async (proxy: ProxyProfile) => {
    if (entries.current.get(proxy.id)?.testing) return
    const entry: TestEntry = { proxy, testing: true }
    entries.current.set(proxy.id, entry)
    setTestStates(Object.fromEntries(entries.current))
    let result: TestResult
    try {
      result = await testProxy({
        id: proxy.id,
        name: proxy.name,
        type: proxy.type,
        host: proxy.host,
        port: proxy.port,
        username: proxy.username ?? ''
      })
    } catch (error) {
      result = { success: false, error: error instanceof Error ? error.message : String(error) }
    }
    if (entries.current.get(proxy.id) !== entry) return
    entries.current.set(proxy.id, { proxy, testing: false, success: result.success, latencyMs: result.latencyMs })
    setTestStates(Object.fromEntries(entries.current))
  }

  return { testStates, handleTestProxy }
}
