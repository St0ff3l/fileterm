import './host-tools-content.css'
import { useEffect, useRef, useState } from 'react'
import type { HostToolQuery, HostToolResult } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { Input } from '../../components/common/input/input'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { AppIcon, type AppIconName } from '../common/app-icon'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { DropdownSelect } from '../common/dropdown-select'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { getLocale, t } from '../../i18n'
import { containerRecords, parseToolRows, type Module, type ToolRow } from './host-tools-model'

export type HostToolsTarget = { tabId: string; revision: string; title: string }

const modules: Module[] = ['services', 'containers', 'processes', 'tmux']
const moduleIcons: Record<Module, AppIconName> = {
  services: 'server',
  containers: 'package',
  processes: 'activity',
  tmux: 'terminal'
}

async function queryHost(target: HostToolsTarget, query: HostToolQuery): Promise<HostToolResult> {
  const api = window.fileterm
  if (!api) throw new Error(t.hostToolsSelectSsh)
  const result = await api.queryHostTool(target.tabId, target.revision, query)
  if (result.timedOut) throw new Error(t.hostToolsTimeout)
  if (result.exitCode !== 0) {
    throw new Error(result.output.trim().slice(0, 600) || t.hostToolsQueryFailed)
  }
  return result
}

export function HostToolsContent({ target }: { target: HostToolsTarget | null }) {
  const [module, setModule] = useState<Module>('services')
  const zh = getLocale() === 'zhCN'
  const labels = zh ? ['服务', '容器', '进程', 'tmux'] : ['Services', 'Containers', 'Processes', 'tmux']
  if (!target) return <div className="host-tools-wing-preview">{t.hostToolsSelectSsh}</div>
  return (
    <div className="host-tools-content">
      <div className="host-tools-host" title={target.title}>
        {target.title}
      </div>
      <SegmentedControl<Module>
        className="host-tools-modules"
        fullWidth
        variant="neutral"
        ariaLabel={t.hostToolsTitle}
        value={module}
        onChange={setModule}
        options={modules.map((value, index) => ({
          value,
          label: (
            <>
              <AppIcon name={moduleIcons[value]} size={14} strokeWidth={1.3} />
              <span className="host-tools-module-label" title={labels[index]}>
                {labels[index]}
              </span>
            </>
          )
        }))}
      />
      <HostToolList key={JSON.stringify([target.tabId, target.revision, module])} target={target} module={module} />
    </div>
  )
}

function HostToolList({ target, module }: { target: HostToolsTarget; module: Module }) {
  const { tabId, revision } = target
  const [rows, setRows] = useState<ToolRow[]>([])
  const [stats, setStats] = useState<Record<string, Record<string, string>>>({})
  const [error, setError] = useState('')
  const [statsError, setStatsError] = useState('')
  const [truncated, setTruncated] = useState(false)
  const [refresh, setRefresh] = useState(0)
  const [loading, setLoading] = useState(true)
  const [filter, setFilter] = useState('')
  const [sort, setSort] = useState('cpu')
  const [selected, setSelected] = useState('')
  const [limit, setLimit] = useState(100)
  const scrollRef = useRef<HTMLDivElement>(null)
  const requestRef = useRef<Promise<void> | null>(null)

  useEffect(() => {
    let cancelled = false
    let timer: ReturnType<typeof setTimeout>
    const currentTarget = { tabId, revision, title: '' }
    const load = async () => {
      await requestRef.current
      if (cancelled) return
      const request = (async () => {
        try {
          const result = await queryHost(currentTarget, { kind: module })
          if (cancelled) return
          const output = result.outputTruncated
            ? result.output.slice(0, result.output.lastIndexOf('\n') + 1)
            : result.output
          setRows(parseToolRows(module, output))
          setTruncated(result.outputTruncated)
          setError('')
          if (module === 'containers') {
            try {
              const sample = await queryHost(currentTarget, { kind: 'containerStats' })
              if (cancelled) return
              if (sample.outputTruncated) throw new Error(t.hostToolsTruncated)
              setStats(Object.fromEntries(containerRecords(sample.output).map((row) => [row.ID, row])))
              setStatsError('')
            } catch (cause) {
              if (cancelled) return
              setStats({})
              setStatsError(String(cause))
            }
          }
        } catch (cause) {
          if (cancelled) return
          setRows([])
          setStats({})
          setStatsError('')
          setTruncated(false)
          setError(String(cause))
        } finally {
          if (!cancelled) setLoading(false)
        }
      })()
      requestRef.current = request
      await request
      if (!cancelled && module === 'containers') timer = setTimeout(() => void load(), 5000)
    }
    void load()
    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [module, refresh, revision, tabId])

  const search = filter.trim().toLocaleLowerCase()
  const visible = rows.filter((row) =>
    [row.name, row.id, row.summary, ...row.fields.map(([, value]) => value)].some((value) =>
      value?.toLocaleLowerCase().includes(search)
    )
  )
  if (module === 'processes') {
    visible.sort((a, b) => {
      if (sort === 'pid') return Number(a.id) - Number(b.id)
      if (sort === 'name') return a.name.localeCompare(b.name)
      return sort === 'memory' ? (b.memory ?? 0) - (a.memory ?? 0) : (b.cpu ?? 0) - (a.cpu ?? 0)
    })
  }

  return (
    <>
      <div className="host-tools-controls">
        <Input
          sizeVariant="sm"
          aria-label={t.hostToolsSearch}
          placeholder={t.hostToolsSearch}
          value={filter}
          onChange={(event) => {
            setFilter(event.target.value)
            setLimit(100)
          }}
        />
        <Button
          className="host-tools-filter-control"
          size="compact"
          variant="ghost"
          aria-label={t.refresh}
          title={t.refresh}
          loading={loading}
          icon={<AppIcon name="refresh" size={14} />}
          onClick={() => {
            setLoading(true)
            setRefresh(refresh + 1)
          }}
        />
      </div>
      {module === 'processes' && (
        <DropdownSelect
          className="host-tools-filter-control"
          value={sort}
          onChange={(value) => {
            setSort(value)
            setLimit(100)
          }}
          options={[
            { value: 'cpu', label: 'CPU %' },
            { value: 'memory', label: 'RAM %' },
            { value: 'pid', label: 'PID' },
            { value: 'name', label: t.hostToolsCommand }
          ]}
        />
      )}
      {error && (
        <div role="alert" className="host-tools-message">
          {error}
        </div>
      )}
      {statsError && (
        <div role="status" className="host-tools-message">
          {statsError}
        </div>
      )}
      {truncated && (
        <div role="status" className="host-tools-message">
          {t.hostToolsTruncated}
        </div>
      )}
      <div className="host-tools-list-region">
        <div className="host-tools-list" ref={scrollRef}>
          {module === 'services' && visible.length > 0 && (
            <div className="host-tools-list-header" aria-hidden="true">
              <span>{t.hostToolsServiceName}</span>
              <span>{t.hostToolsServiceStatus}</span>
            </div>
          )}
          {!error && !visible.length && (
            <p className="host-tools-empty">{loading ? t.hostToolsLoading : t.hostToolsEmpty}</p>
          )}
          {visible.slice(0, limit).map((row) => {
            const sample = stats[row.id]
            const summary = sample ? `${row.summary} · CPU ${sample.CPUPerc} · RAM ${sample.MemUsage}` : row.summary
            return (
              <article className="host-tools-row" key={row.id}>
                <button
                  type="button"
                  className="host-tools-row-trigger"
                  aria-expanded={selected === row.id}
                  onClick={() => setSelected(selected === row.id ? '' : row.id)}
                >
                  <span className="host-tools-row-name" title={row.name}>
                    {row.name}
                  </span>
                  <span className="host-tools-row-meta" title={summary}>
                    {summary}
                  </span>
                  <span className="host-tools-row-arrow" aria-hidden="true">
                    <AppIcon name="chevron-right" size={12} />
                  </span>
                </button>
                {selected === row.id && <HostToolDetail row={row} module={module} target={target} stats={sample} />}
              </article>
            )
          })}
          {limit < visible.length && (
            <Button size="compact" variant="ghost" onClick={() => setLimit(limit + 100)}>
              {t.hostToolsMore}
            </Button>
          )}
        </div>
        <VerticalScrollbar scrollRef={scrollRef} ariaLabel={t.scrollContent} />
      </div>
    </>
  )
}

function HostToolDetail({
  row,
  module,
  target,
  stats
}: {
  row: ToolRow
  module: Module
  target: HostToolsTarget
  stats?: Record<string, string>
}) {
  const [mode, setMode] = useState<'details' | 'logs' | null>(null)
  const [output, setOutput] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [confirm, setConfirm] = useState(false)
  const mounted = useRef(false)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const zh = getLocale() === 'zhCN'
  const fieldLabels: Record<string, string> = zh
    ? {
        image: '镜像',
        ports: '端口',
        id: '容器 ID',
        load: '加载状态',
        description: '说明',
        parent: '父进程 PID',
        elapsed: '运行时长',
        state: '状态',
        summary: '概况',
        command: '命令',
        windows: '窗口数',
        clients: '已连接客户端',
        cpu: 'CPU',
        memory: '内存',
        net: '网络 I/O',
        disk: '磁盘 I/O',
        pids: '进程和线程数'
      }
    : {
        image: 'Image',
        ports: 'Ports',
        id: 'Container ID',
        load: 'Load',
        description: 'Description',
        parent: 'Parent PID',
        elapsed: 'Elapsed',
        state: 'State',
        summary: 'Summary',
        command: 'Command',
        windows: 'Windows',
        clients: 'Attached clients',
        cpu: 'CPU',
        memory: 'Memory',
        net: 'Network I/O',
        disk: 'Block I/O',
        pids: 'Processes and threads'
      }
  const fields: ToolRow['fields'] = module === 'services' ? [...row.fields] : [['summary', row.summary], ...row.fields]
  if (stats) {
    fields.push(
      ['cpu', stats.CPUPerc],
      ['memory', stats.MemUsage],
      ['net', stats.NetIO],
      ['disk', stats.BlockIO],
      ['pids', stats.PIDs]
    )
  }
  async function read(next: 'details' | 'logs') {
    setBusy(true)
    setError('')
    setMode(next)
    setOutput('')
    try {
      const result = await queryHost(target, {
        kind: next === 'details' ? 'containerDetails' : 'containerLogs',
        id: row.id
      })
      if (!mounted.current) return
      setOutput(result.output)
      if (result.outputTruncated) setError(t.hostToolsTruncated)
    } catch (cause) {
      if (mounted.current) setError(String(cause))
    } finally {
      if (mounted.current) setBusy(false)
    }
  }
  async function attach() {
    if (busy || !/^\$\d+$/.test(row.id)) return
    setBusy(true)
    setError('')
    try {
      const api = window.fileterm
      if (!api) throw new Error(t.hostToolsSelectSsh)
      await api.writeTerminal(target.tabId, `tmux attach-session -t '${row.id}'\r`, undefined, target.revision)
      if (mounted.current) setConfirm(false)
    } catch (cause) {
      if (mounted.current) setError(String(cause))
    } finally {
      if (mounted.current) setBusy(false)
    }
  }
  return (
    <div className="host-tools-detail">
      <dl>
        {fields
          .filter(([, value]) => value)
          .map(([label, value]) => (
            <div key={label}>
              <dt>{fieldLabels[label]}</dt>
              <dd>{value}</dd>
            </div>
          ))}
      </dl>
      {module === 'containers' && (
        <div className="host-tools-controls">
          <Button size="compact" variant="ghost" disabled={busy} onClick={() => void read('details')}>
            {t.hostToolsDetails}
          </Button>
          <Button size="compact" variant="ghost" disabled={busy} onClick={() => void read('logs')}>
            {t.hostToolsLogs}
          </Button>
        </div>
      )}
      {mode && <pre tabIndex={0}>{busy ? t.hostToolsLoading : output || (error ? '' : t.hostToolsEmpty)}</pre>}
      {error && !confirm && <p role="alert">{error}</p>}
      {module === 'tmux' && (
        <Button
          size="compact"
          variant="ghost"
          onClick={() => {
            setError('')
            setConfirm(true)
          }}
        >
          {t.hostToolsAttach}
        </Button>
      )}
      {confirm && (
        <ConfirmActionDialog
          title={t.hostToolsAttach}
          description={t.hostToolsAttachPrompt}
          confirmLabel={t.hostToolsAttach}
          errorMessage={error}
          isSubmitting={busy}
          onConfirm={() => void attach()}
          onClose={() => {
            if (!busy) setConfirm(false)
          }}
        />
      )}
    </div>
  )
}
