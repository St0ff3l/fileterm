// Stream existing performance logs instead of attaching a network inspector to WebView2.
// Pass rotated files oldest first, or pipe lines on stdin. Never forward log messages.
import { once } from 'node:events'
import { createReadStream } from 'node:fs'
import { createInterface } from 'node:readline'

function counters(source, keys) {
  const result = {}
  for (const key of keys) {
    if (Number.isFinite(source?.[key])) result[key] = source[key]
  }
  return result
}

function sample(line) {
  const match =
    /^(\d+) \[(?:INFO|DEBUG)\] \[(app:windows-performance|renderer:performance)\] category=performance (\{.*\})$/.exec(
      line
    )
  if (!match) return
  let body
  try {
    body = JSON.parse(match[3])
  } catch {
    // A rotated or truncated record should not discard subsequent samples.
    return
  }
  const at = Number(match[1])
  const { event } = body
  if (match[2] === 'app:windows-performance') {
    if (event !== 'windows-native-health' || !Array.isArray(body.processes?.samples)) return
    return {
      at,
      event,
      ...counters(body, ['sampleIntervalMs']),
      ...counters(body.processes, ['count', 'memoryReadCount', 'webview2Count']),
      truncated: typeof body.processes.truncated === 'boolean' ? body.processes.truncated : undefined,
      processes: body.processes.samples.map((entry) =>
        counters(entry, ['pid', 'privateBytes', 'workingSetBytes', 'cpuPercentOneCore'])
      )
    }
  }
  if (event !== 'renderer-health') return
  const output = body.native?.terminalOutput
  return {
    at,
    event,
    ...counters(body, [
      'uptimeMs',
      'usedJSHeapBytes',
      'ipcCallbackCount',
      'domNodeCount',
      'canvasCount',
      'terminalCount',
      'maxEventLoopGapMs'
    ]),
    ...counters(body.terminalOutput, [
      'receivedBatches',
      'parsedBatches',
      'acknowledgedBatches',
      'parseFailures',
      'ackFailures',
      'ackRetries',
      'pendingBatches',
      'pendingAcknowledgements',
      'oldestTrackedAckAgeMs'
    ]),
    ...counters(body.terminalResources, [
      'transcriptCharacters',
      'pendingXtermCharacters',
      'normalBufferRows',
      'alternateBufferRows',
      'uniqueWebglAtlasBytesEstimate',
      'uniqueWebglAtlasGlyphs'
    ]),
    ...counters(body.native, ['tokioAliveTasks', 'tokioGlobalQueueDepth']),
    ...counters(output, ['inFlight', 'queuedBytes', 'queuedBatches']),
    windows: Array.isArray(output?.windowProgress)
      ? output.windowProgress.map((entry) =>
          counters(entry, [
            'issuedBatches',
            'lastAcknowledgedDeliveryId',
            'oldestPendingDeliveryId',
            'inFlight',
            'queuedBytes'
          ])
        )
      : undefined
  }
}

const files = process.argv.slice(2)
for (const file of files.length ? files : [null]) {
  const input = file === null ? process.stdin : createReadStream(file)
  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    const record = sample(line)
    if (record && !process.stdout.write(JSON.stringify(record) + '\n')) await once(process.stdout, 'drain')
  }
}
