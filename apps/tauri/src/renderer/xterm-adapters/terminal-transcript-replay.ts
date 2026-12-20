export const TERMINAL_TRANSCRIPT_LIMIT = 200_000
const TERMINAL_TRANSCRIPT_RETAINED_THRESHOLD = TERMINAL_TRANSCRIPT_LIMIT - 20_000
const MERGE_LIMIT = 4096

// Keep the replay window in pieces. Joining and then slicing the entire history
// for every small write repeatedly flattens up to 200k characters in WebView2.
export class TerminalTranscript {
  private parts: string[] = []
  private size = 0

  get length() {
    return this.size
  }

  get current() {
    return this.parts.join('')
  }

  set current(snapshot: string) {
    this.parts = snapshot ? [snapshot] : []
    this.size = snapshot.length
  }

  append(chunk: string) {
    if (!chunk) return
    const last = this.parts.length - 1
    // Pack tiny writes without retaining a chain of individual keystrokes.
    if (last >= 0 && this.parts[last].length + chunk.length <= MERGE_LIMIT) {
      this.parts[last] = [this.parts[last], chunk].join('')
    } else {
      this.parts.push(chunk)
    }
    this.size += chunk.length
    if (this.size < TERMINAL_TRANSCRIPT_RETAINED_THRESHOLD) return

    const excess = this.size - TERMINAL_TRANSCRIPT_LIMIT
    if (excess > 0) {
      const previous = this.dropPrefix(excess)
      if (previous === '\r' || previous === '\n') return
    }

    // ESC belongs to the retained text. CR/LF are consumed, except when
    // the only boundary is at the very end (the long-line fallback).
    let offset = 0
    for (const part of this.parts) {
      const boundary = nextReplayBoundary(part, 0)
      if (boundary !== -1) {
        const cut = offset + boundary
        if (cut > 0 && cut < this.size) this.dropPrefix(cut)
        return
      }
      offset += part.length
    }
  }

  private dropPrefix(count: number) {
    this.size -= count
    while (count > this.parts[0].length) {
      count -= this.parts[0].length
      this.parts.shift()
    }
    const first = this.parts[0]
    if (count === first.length) this.parts.shift()
    else this.parts[0] = first.slice(count)
    return first[count - 1]
  }
}

export function trimTranscript(transcript: string) {
  // The native session buffer is intentionally trimmed before it reaches the
  // renderer. That means a 180k snapshot can already begin in the middle of a
  // CSI/OSC sequence even though it is below the renderer's 200k limit. When
  // replayed after a tab switch, xterm would then inherit a bogus parser/style
  // state and TUI applications could render as a mostly blank/black screen.
  // Start long snapshots at the next line/control boundary instead.
  const requestedStart =
    transcript.length > TERMINAL_TRANSCRIPT_LIMIT
      ? transcript.length - TERMINAL_TRANSCRIPT_LIMIT
      : transcript.length >= TERMINAL_TRANSCRIPT_RETAINED_THRESHOLD
        ? 0
        : -1
  if (requestedStart < 0) {
    return transcript
  }

  const safeStart = findTranscriptReplayBoundary(transcript, requestedStart)
  return transcript.slice(safeStart)
}

function findTranscriptReplayBoundary(value: string, requestedStart: number) {
  if (requestedStart < 0 || requestedStart >= value.length) {
    return Math.max(0, requestedStart)
  }

  // A native snapshot may already start in the middle of a control sequence.
  // Keep an existing escape/line boundary, but otherwise move forward to the
  // next one instead of replaying a partial CSI/OSC prefix.
  if (
    (requestedStart === 0 && value[0] === '\u001b') ||
    (requestedStart > 0 &&
      (value[requestedStart] === '\u001b' || value[requestedStart - 1] === '\n' || value[requestedStart - 1] === '\r'))
  ) {
    return requestedStart
  }

  const boundary = nextReplayBoundary(value, requestedStart)
  // A long unbroken line retains the bounded tail even without a safe boundary.
  return boundary !== -1 && boundary < value.length ? boundary : requestedStart
}

function nextReplayBoundary(value: string, requestedStart: number) {
  if (value[requestedStart] === '\u001b') return requestedStart
  const nextEscape = value.indexOf('\u001b', requestedStart)
  const nextLineFeed = value.indexOf('\n', requestedStart)
  const nextCarriageReturn = value.indexOf('\r', requestedStart)
  let safeStart = Infinity

  if (nextEscape >= 0) {
    safeStart = Math.min(safeStart, nextEscape)
  }
  if (nextLineFeed >= 0) {
    safeStart = Math.min(safeStart, nextLineFeed + 1)
  }
  if (nextCarriageReturn >= 0) {
    safeStart = Math.min(safeStart, nextCarriageReturn + 1)
  }

  return safeStart === Infinity ? -1 : safeStart
}
