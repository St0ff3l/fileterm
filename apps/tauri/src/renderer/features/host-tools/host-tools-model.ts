export type Module = 'services' | 'containers' | 'processes' | 'tmux'
export type ToolRow = {
  id: string
  name: string
  summary: string
  fields: [string, string][]
  cpu?: number
  memory?: number
}

export type HostToolListSnapshot = {
  rows: ToolRow[]
  stats: Record<string, Record<string, string>>
  error: string
  statsError: string
  truncated: boolean
  nextPollAt?: number
}

export type HostToolListCache = Map<string, HostToolListSnapshot>

export function rememberHostToolList(cache: HostToolListCache, key: string, snapshot: HostToolListSnapshot) {
  cache.delete(key)
  cache.set(key, snapshot)
  if (cache.size > 24) {
    const oldest = cache.keys().next()
    if (!oldest.done) cache.delete(oldest.value)
  }
}

export function containerRecords(output: string) {
  return output
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => JSON.parse(line) as Record<string, string>)
}

export function parseToolRows(module: Module, output: string): ToolRow[] {
  if (module === 'containers') {
    return containerRecords(output).map((row) => ({
      id: row.ID,
      name: row.Names,
      summary: row.Status,
      fields: [
        ['image', row.Image],
        ['ports', row.Ports],
        ['id', row.ID]
      ]
    }))
  }
  const lines = output.trim() ? output.trimEnd().split(/\r?\n/) : []
  if (module === 'processes') lines.shift()
  return lines.flatMap((line): ToolRow[] => {
    if (module === 'services') {
      const match = line.trim().match(/^(\S+\.service)\s+(\S+)\s+(\S+)\s+(\S+)(?:\s+(.*))?$/)
      if (!match) return []
      const [, id, load, active, sub, description] = match
      return [
        {
          id,
          name: id,
          summary: `${active} · ${sub}`,
          fields: [
            ['load', load],
            ['description', description]
          ]
        }
      ]
    }
    if (module === 'tmux') {
      const match = line.match(/^(\$\d+) (\d+) (\d+) (.*)$/)
      if (!match) return []
      const [, id, windows, clients, name] = match
      return [
        {
          id,
          name,
          summary: id,
          fields: [
            ['windows', windows],
            ['clients', clients]
          ]
        }
      ]
    }
    const match = line.trim().match(/^(\d+)\s+(\d+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)(?:\s+(.*))?$/)
    if (!match) return []
    const [, id, parent, user, cpu, memory, elapsed, state, command] = match
    return [
      {
        id,
        name: command || id,
        summary: `PID ${id} · ${user} · CPU ${cpu}% · ${memory}% RAM`,
        fields: [
          ['parent', parent],
          ['elapsed', elapsed],
          ['state', state],
          ['command', command]
        ],
        cpu: Number(cpu),
        memory: Number(memory)
      }
    ]
  })
}
