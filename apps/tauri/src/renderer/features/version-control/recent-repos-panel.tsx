import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { repoDisplayName, type RecentVersionControlRepo } from './recent-repos'
import './recent-repos.css'

type ListProps = {
  items: RecentVersionControlRepo[]
  activePath?: string
  onSelect(path: string): void
  onTogglePin(path: string): void
  onRemove(path: string): void
}

function RecentRepoList({ items, activePath, onSelect, onTogglePin, onRemove }: ListProps) {
  const scrollRef = useRef<HTMLDivElement>(null)
  return (
    <div className="vc-recent-scroll">
      <div className="vc-recent-scroll-body" ref={scrollRef}>
        {items.map((item) => {
          const name = repoDisplayName(item.path)
          const active = activePath === item.path
          return (
            <div
              key={item.path}
              className="vc-recent-item"
              data-active={active || undefined}
              data-pinned={item.pinned || undefined}
            >
              <button type="button" className="vc-recent-open" title={item.path} onClick={() => onSelect(item.path)}>
                <span className="vc-recent-kind">{item.kind === 'git' ? 'Git' : 'SVN'}</span>
                <span className="vc-recent-info">
                  <span className="vc-recent-name">{name}</span>
                  <span className="vc-recent-path">{item.path}</span>
                </span>
              </button>
              <div className="vc-recent-actions">
                <button
                  type="button"
                  className="vc-recent-action"
                  aria-pressed={Boolean(item.pinned)}
                  aria-label={item.pinned ? t.vcUnpinRepo : t.vcPinRepo}
                  title={item.pinned ? t.vcUnpinRepo : t.vcPinRepo}
                  onClick={() => onTogglePin(item.path)}
                >
                  <AppIcon name="star" size={12} />
                </button>
                <button
                  type="button"
                  className="vc-recent-action"
                  aria-label={t.vcRemoveRecentRepo}
                  title={t.vcRemoveRecentRepo}
                  onClick={() => onRemove(item.path)}
                >
                  <AppIcon name="close" size={11} />
                </button>
              </div>
            </div>
          )
        })}
      </div>
      <VerticalScrollbar scrollRef={scrollRef} ariaLabel={t.vcRecentPaths} />
    </div>
  )
}

export function RecentReposEmptySection({ items, onSelect, onTogglePin, onRemove }: Omit<ListProps, 'activePath'>) {
  if (!items.length) return null
  return (
    <section className="vc-recent-card" aria-label={t.vcRecentPaths}>
      <header className="vc-recent-card-head">
        <AppIcon name="history" size={13} />
        <span>{t.vcRecentPaths}</span>
        <span className="vc-count-badge">{items.length}</span>
      </header>
      <RecentRepoList items={items} onSelect={onSelect} onTogglePin={onTogglePin} onRemove={onRemove} />
    </section>
  )
}

export function RecentReposMenuButton({
  items,
  activePath,
  disabled = false,
  onSelect,
  onTogglePin,
  onRemove
}: ListProps & { disabled?: boolean }) {
  const [open, setOpen] = useState(false)
  const [pos, setPos] = useState<{ top: number; left: number; maxWidth: number } | null>(null)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const popoverRef = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    if (!open || !triggerRef.current) return
    const rect = triggerRef.current.getBoundingClientRect()
    const width = Math.min(360, window.innerWidth - 16)
    const left = Math.max(8, Math.min(rect.right - width, window.innerWidth - width - 8))
    const top = Math.min(rect.bottom + 4, window.innerHeight - 120)
    setPos({ top, left, maxWidth: width })
  }, [open, items.length])

  useEffect(() => {
    if (!open) return
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null
      if (!target) return
      if (triggerRef.current?.contains(target) || popoverRef.current?.contains(target)) return
      setOpen(false)
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false)
        triggerRef.current?.focus()
      }
    }
    const onResize = () => setOpen(false)
    document.addEventListener('pointerdown', onPointerDown)
    document.addEventListener('keydown', onKeyDown)
    window.addEventListener('resize', onResize)
    return () => {
      document.removeEventListener('pointerdown', onPointerDown)
      document.removeEventListener('keydown', onKeyDown)
      window.removeEventListener('resize', onResize)
    }
  }, [open])

  if (!items.length) return null

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        className="vc-path-action vc-recent-trigger"
        disabled={disabled}
        aria-label={t.vcRecentPaths}
        title={t.vcRecentPaths}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
      >
        <AppIcon name="history" size={12} />
      </button>
      {open &&
        pos &&
        createPortal(
          <div
            ref={popoverRef}
            className="vc-recent-popover"
            role="menu"
            aria-label={t.vcRecentPaths}
            style={{ top: pos.top, left: pos.left, width: pos.maxWidth }}
          >
            <div className="vc-recent-card-head">
              <AppIcon name="history" size={12} />
              <span>{t.vcRecentPaths}</span>
              <span className="vc-count-badge">{items.length}</span>
            </div>
            <RecentRepoList
              items={items}
              activePath={activePath}
              onSelect={(path) => {
                setOpen(false)
                onSelect(path)
              }}
              onTogglePin={onTogglePin}
              onRemove={onRemove}
            />
          </div>,
          document.body
        )}
    </>
  )
}
