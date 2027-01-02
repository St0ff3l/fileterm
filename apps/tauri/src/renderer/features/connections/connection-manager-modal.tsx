import { Input } from '../../components/common/input/input'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { isDesktopOnlySession, type ConnectionProfile, type ConnectionFolder } from '@fileterm/core'
import { useState, useMemo, useRef, useEffect, type DragEvent } from 'react'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { formatMessage, t } from '../../i18n'
import { connectionProfileSummary } from '../../app/connection-profile-summary'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { ManagerInlineFolderRow } from '../common/manager-inline-folder-row'
import { targetsNestedManagerControl } from '../common/manager-interactions'
import { managerDropClass, resolveManagerDropPosition } from '../common/manager-drag'
import { usePointerSortFallback, type PointerSortTarget } from '../../hooks/use-pointer-sort-fallback'
import { buildConnectionTree, sortConnectionNodes, type ConnectionTreeNode } from './connection-tree'
import { ContextMenu } from '../common/context-menu'
import {
  ManagerSortHeader,
  managerSortColumnLabel
} from '../../components/common/manager-sort-header/manager-sort-header'
import { useConnectionManagerSort } from './use-connection-manager-sort'

export function ConnectionManagerModal({
  profiles,
  folders,
  onClose,
  onCreate,
  onDeleteProfile,
  onEditProfile,
  onOpenProfile,
  onCreateFolder,
  onDeleteFolder,
  onUpdateFolder,
  onUpdateOrder,
  standalone = false,
  inline = false,
  onActiveFolderChange,
  onImportConnections,
  onExportConnections
}: {
  profiles: ConnectionProfile[]
  folders: ConnectionFolder[]
  onClose(): void
  onCreate(): void
  onDeleteProfile(profileId: string): Promise<unknown> | boolean | void
  onEditProfile(profile: ConnectionProfile, copy?: boolean): Promise<unknown> | void
  onOpenProfile(profileId: string): void
  onCreateFolder(name: string): Promise<boolean> | boolean | void
  onDeleteFolder(folderId: string): Promise<unknown> | boolean | void
  onUpdateFolder(folderId: string, updates: Partial<ConnectionFolder>): Promise<boolean> | boolean | void
  onUpdateOrder(id: string, newParentId: string | undefined, newOrder: number): Promise<boolean> | boolean | void
  standalone?: boolean
  inline?: boolean
  onActiveFolderChange?(name: string): void
  onImportConnections?(source?: 'files' | 'folder'): void
  onExportConnections?(): void
}) {
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(new Set())
  const [activeFolderId, setActiveFolderId] = useState<'all' | string>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const { sort, headerProps } = useConnectionManagerSort()
  const sortNodes = (nodes: ConnectionTreeNode[]) => sortConnectionNodes(nodes, sort)
  const [draggingId, setDraggingId] = useState<string | null>(null)
  const [dragOverId, setDragOverId] = useState<string | null>(null)
  const [dragPosition, setDragPosition] = useState<'top' | 'bottom' | 'inside' | null>(null)
  const [isCreatingFolder, setIsCreatingFolder] = useState(false)
  const [isActionsExpanded, setIsActionsExpanded] = useState(false)
  const [newFolderName, setNewFolderName] = useState('')
  const [editingFolder, setEditingFolder] = useState<{ id: string; name: string } | null>(null)
  const [pendingDelete, setPendingDelete] = useState<
    { kind: 'folder'; id: string; name: string } | { kind: 'profile'; id: string; name: string } | null
  >(null)
  const [isDeleting, setIsDeleting] = useState(false)
  const [deleteError, setDeleteError] = useState<string | null>(null)
  const [contextMenu, setContextMenu] = useState<{ nodeId: string; position: { x: number; y: number } } | null>(null)
  const deleteInFlightRef = useRef(false)
  const [openingProfileId, setOpeningProfileId] = useState<string | null>(null)
  const profileEditorOpenInFlightRef = useRef(false)
  const [renamingFolderId, setRenamingFolderId] = useState<string | null>(null)
  const folderRenameInFlightRef = useRef(false)
  const suppressRowClickRef = useRef(false)
  const dragStateRef = useRef<{
    draggingId: string | null
    targetId: string | null
    position: 'top' | 'bottom' | 'inside' | null
  }>({ draggingId: null, targetId: null, position: null })

  const stopInteractiveEvent = (event: React.SyntheticEvent) => {
    event.stopPropagation()
  }

  const handleEditProfile = async (profile: ConnectionProfile, copy = false) => {
    if (profileEditorOpenInFlightRef.current) {
      return
    }

    profileEditorOpenInFlightRef.current = true
    setOpeningProfileId(profile.id)
    try {
      await onEditProfile(profile, copy)
    } catch (error) {
      console.error('Failed to open connection editor:', error)
    } finally {
      profileEditorOpenInFlightRef.current = false
      setOpeningProfileId(null)
    }
  }

  const toggleFolder = (folderId: string, event?: React.MouseEvent) => {
    event?.stopPropagation()
    setExpandedFolders((prev) => {
      const next = new Set(prev)
      if (next.has(folderId)) next.delete(folderId)
      else next.add(folderId)
      return next
    })
  }

  const saveFolderRename = async () => {
    if (!editingFolder || folderRenameInFlightRef.current) return
    const target = editingFolder
    const name = target.name.trim()
    const current = folders.find((folder) => folder.id === target.id)
    if (!name || name === current?.name) {
      setEditingFolder(null)
      return
    }

    folderRenameInFlightRef.current = true
    setRenamingFolderId(target.id)
    try {
      const result = await onUpdateFolder(target.id, { name })
      if (result !== false) setEditingFolder(null)
    } finally {
      folderRenameInFlightRef.current = false
      setRenamingFolderId(null)
    }
  }

  const tree = useMemo(() => buildConnectionTree(profiles, folders), [profiles, folders])

  const countProfilesInNodes = (nodes: ConnectionTreeNode[]): number => {
    return nodes.reduce((total, node) => {
      if (node.type !== 'folder') {
        return total + 1
      }
      return total + countProfilesInNodes(node.children)
    }, 0)
  }

  const folderNavItems = useMemo(() => {
    const items: Array<{ id: 'all' | string; name: string; count: number; depth: number }> = [
      { id: 'all', name: t.allConnections, count: profiles.length, depth: 0 }
    ]

    const walkFolders = (nodes: ConnectionTreeNode[], depth: number) => {
      nodes.forEach((node) => {
        if (node.type !== 'folder') {
          return
        }
        items.push({
          id: node.id,
          name: node.name,
          count: countProfilesInNodes(node.children),
          depth
        })
        walkFolders(node.children, depth + 1)
      })
    }

    walkFolders(tree.roots, 0)
    return items
  }, [profiles.length, tree.roots, t.allConnections])

  const activeFolderNode = activeFolderId === 'all' ? null : tree.map.get(activeFolderId)
  const resolvedActiveFolderId = activeFolderNode?.type === 'folder' ? activeFolderId : 'all'
  const activeBaseNodes = activeFolderNode?.type === 'folder' ? activeFolderNode.children : tree.roots

  useEffect(() => {
    const name = resolvedActiveFolderId === 'all' ? t.allConnections : activeFolderNode?.name || ''
    onActiveFolderChange?.(name)
  }, [resolvedActiveFolderId, activeFolderNode, onActiveFolderChange, t.allConnections])

  const visibleNodes = useMemo(() => {
    const query = searchQuery.trim().toLocaleLowerCase()
    if (!query) {
      return activeBaseNodes
    }

    const matches: ConnectionTreeNode[] = []
    const walkNodes = (nodes: ConnectionTreeNode[]) => {
      nodes.forEach((node) => {
        const searchableText =
          node.type === 'folder'
            ? node.name
            : [
                node.name,
                node.host,
                String(node.port),
                node.username,
                node.type,
                node.note ?? '',
                ...(node.tags ?? []),
                connectionProfileSummary(node)
              ].join(' ')

        if (searchableText.toLocaleLowerCase().includes(query)) {
          matches.push(node)
        }
        if (node.type === 'folder') {
          walkNodes(node.children)
        }
      })
    }

    walkNodes(activeBaseNodes)
    return matches
  }, [activeBaseNodes, searchQuery])

  const clearDragState = () => {
    dragStateRef.current = { draggingId: null, targetId: null, position: null }
    setDraggingId(null)
    setDragOverId(null)
    setDragPosition(null)
    window.setTimeout(() => {
      suppressRowClickRef.current = false
    }, 0)
  }

  const setDropTarget = (targetId: string, position: 'top' | 'bottom' | 'inside') => {
    dragStateRef.current.targetId = targetId
    dragStateRef.current.position = position
    setDragOverId(targetId)
    setDragPosition(position)
  }

  const positionForTarget = (targetId: string, element: HTMLElement, clientY: number) => {
    if (targetId === 'all') return 'inside' as const
    if (element.closest('.connection-manager-sidebar')) return 'inside' as const
    const targetNode = tree.map.get(targetId)
    if (!targetNode) return null
    return resolveManagerDropPosition(element, clientY, targetNode.type === 'folder')
  }

  const moveToRoot = (id: string) => {
    if (sort !== 'manual') return
    const rootSiblings = tree.roots.filter((node) => node.id !== id)
    const lastRoot = rootSiblings[rootSiblings.length - 1]
    onUpdateOrder(id, undefined, (lastRoot?.order ?? 0) + 1000)
  }

  const applyDrop = (activeDraggingId: string, targetId: string, activePosition: 'top' | 'bottom' | 'inside') => {
    if (sort !== 'manual') return
    if (targetId === 'all') {
      moveToRoot(activeDraggingId)
      return
    }
    if (activeDraggingId === targetId) return

    const draggedNode = tree.map.get(activeDraggingId)
    const targetNode = tree.map.get(targetId)
    if (!draggedNode || !targetNode) return

    // Prevent dropping a folder into its own descendant.
    let current: ConnectionTreeNode | undefined = targetNode
    while (current?.parentId) {
      if (current.parentId === activeDraggingId) return
      current = tree.map.get(current.parentId)
    }

    const targetParent = targetNode.parentId ? tree.map.get(targetNode.parentId) : undefined
    let newParentId = targetParent?.type === 'folder' ? targetParent.id : undefined
    const siblings = targetParent?.type === 'folder' ? targetParent.children : tree.roots
    let newOrder = targetNode.order ?? 0

    if (activePosition === 'inside' && targetNode.type === 'folder') {
      newParentId = targetNode.id
      const children = targetNode.children || []
      newOrder = children.length > 0 ? (children[children.length - 1].order ?? 0) + 1000 : 1000
      setExpandedFolders((prev) => new Set(prev).add(targetNode.id))
    } else {
      const targetIndex = siblings.findIndex((sibling) => sibling.id === targetId)
      if (activePosition === 'top') {
        const previous = siblings[targetIndex - 1]
        newOrder = previous ? ((previous.order ?? 0) + (targetNode.order ?? 0)) / 2 : (targetNode.order ?? 0) - 1000
      } else {
        const next = siblings[targetIndex + 1]
        newOrder = next ? ((next.order ?? 0) + (targetNode.order ?? 0)) / 2 : (targetNode.order ?? 0) + 1000
      }
    }
    onUpdateOrder(activeDraggingId, newParentId, newOrder)
  }

  const handlePointerDown = usePointerSortFallback<string>({
    onStart: (id) => {
      suppressRowClickRef.current = true
      dragStateRef.current = { draggingId: id, targetId: null, position: null }
      setDraggingId(id)
    },
    onTarget: (id, target: PointerSortTarget, clientY) => {
      if (id === target.id) return
      const position = positionForTarget(target.id, target.element, clientY)
      if (position) setDropTarget(target.id, position)
    },
    onDrop: (id, target, clientY) => {
      if (target && id !== target.id) {
        const position = positionForTarget(target.id, target.element, clientY)
        if (position) applyDrop(id, target.id, position)
      }
      clearDragState()
    },
    onCancel: clearDragState
  })

  const handleDragStart = (e: DragEvent, id: string) => {
    e.stopPropagation()
    suppressRowClickRef.current = true
    dragStateRef.current = { draggingId: id, targetId: null, position: null }
    setDraggingId(id)
    e.dataTransfer.effectAllowed = 'move'
    // For firefox
    e.dataTransfer.setData('text/plain', id)
  }

  const handleDragOver = (e: DragEvent, targetId: string) => {
    e.preventDefault()
    e.stopPropagation()
    if (dragStateRef.current.draggingId === targetId) return

    const position = positionForTarget(targetId, e.currentTarget as HTMLElement, e.clientY)
    if (position) setDropTarget(targetId, position)
  }

  const handleRootDragOver = (e: DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    if (dragStateRef.current.draggingId) {
      setDropTarget('all', 'inside')
    }
  }

  const handleRootDragLeave = (e: DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    // WebKit can emit dragleave while moving over a child span. Keep the
    // logical target in the ref until the next dragover/drop event.
  }

  const handleRootDrop = (e: DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    const activeDraggingId = dragStateRef.current.draggingId
    if (activeDraggingId) moveToRoot(activeDraggingId)
    clearDragState()
  }

  const handleDragLeave = (e: DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    // See handleRootDragLeave: clearing React state here races Tauri WRY's
    // nested dragleave events and made an inside-folder drop become a no-op.
  }

  const handleDrop = (e: DragEvent, targetId: string) => {
    e.preventDefault()
    e.stopPropagation()
    const activeDraggingId = dragStateRef.current.draggingId || e.dataTransfer.getData('text/plain') || null
    let activePosition = dragStateRef.current.targetId === targetId ? dragStateRef.current.position : dragPosition
    if (!activeDraggingId || activeDraggingId === targetId) {
      clearDragState()
      return
    }

    if (!activePosition) {
      activePosition = positionForTarget(targetId, e.currentTarget as HTMLElement, e.clientY)
    }
    if (activePosition) applyDrop(activeDraggingId, targetId, activePosition)
    clearDragState()
  }

  const handleDragEnd = () => {
    clearDragState()
  }

  const renderNode = (node: ConnectionTreeNode, depth: number, options: { includeChildren?: boolean } = {}) => {
    const includeChildren = options.includeChildren ?? true
    const isFolder = node.type === 'folder'
    const isExpanded = expandedFolders.has(node.id)
    const isDragOver = dragOverId === node.id
    const isDragging = draggingId === node.id

    const dropClass = managerDropClass(isDragOver, dragPosition)

    return (
      <div key={node.id}>
        <div
          className={`manager-row ${isFolder ? 'folder-row' : ''} ${dropClass} ${isDragging ? 'dragging' : ''}`}
          data-fileterm-sort-id={node.id}
          data-fileterm-sort-kind={isFolder ? 'folder' : 'profile'}
          draggable={false}
          onPointerDown={(event) => {
            if (sort === 'manual' && !targetsNestedManagerControl(event)) {
              handlePointerDown(event, node.id)
            }
          }}
          onDragStart={(e) => handleDragStart(e, node.id)}
          onDragOver={(e) => handleDragOver(e, node.id)}
          onDragLeave={handleDragLeave}
          onDrop={(e) => handleDrop(e, node.id)}
          onDragEnd={handleDragEnd}
          onDoubleClick={(event) => {
            if (targetsNestedManagerControl(event) || suppressRowClickRef.current) {
              return
            }
            if (isFolder) {
              toggleFolder(node.id)
              return
            }
            onOpenProfile(node.id)
          }}
          onContextMenu={(event) => {
            if (targetsNestedManagerControl(event)) return
            event.preventDefault()
            event.stopPropagation()
            setContextMenu({ nodeId: node.id, position: { x: event.clientX, y: event.clientY } })
          }}
          onClick={(event) => {
            if (targetsNestedManagerControl(event) || suppressRowClickRef.current) {
              return
            }
            if (isFolder) {
              toggleFolder(node.id)
            }
          }}
          onKeyDown={(event) => {
            if (targetsNestedManagerControl(event) || event.key !== 'Enter') {
              return
            }
            event.preventDefault()
            if (isFolder) {
              toggleFolder(node.id)
              return
            }
            onOpenProfile(node.id)
          }}
          role="button"
          tabIndex={0}
        >
          <span className="manager-name-cell" style={{ paddingLeft: `${depth * 18}px` }}>
            {isFolder && (
              <span
                className="folder-icon manager-folder-toggle"
                style={{ transform: isExpanded ? 'rotate(90deg)' : 'none' }}
              >
                <AppIcon name="chevron-right" size={12} />
              </span>
            )}
            {!isFolder && (
              <span className="manager-node-icon">
                <AppIcon name="server" size={14} />
              </span>
            )}
            {isFolder && editingFolder?.id === node.id ? (
              <Input
                sizeVariant="embedded"
                autoFocus
                className="manager-inline-input"
                disabled={renamingFolderId === node.id}
                value={editingFolder.name}
                onBlur={() => void saveFolderRename()}
                onChange={(event) => setEditingFolder({ id: node.id, name: event.target.value })}
                onClick={stopInteractiveEvent}
                onKeyDown={(event) => {
                  event.stopPropagation()
                  if (event.key === 'Enter') void saveFolderRename()
                  if (event.key === 'Escape' && !folderRenameInFlightRef.current) setEditingFolder(null)
                }}
              />
            ) : (
              <span className="manager-node-name">{node.name}</span>
            )}
          </span>
          <span title={node.type === 'serial' || node.type === 'svn' ? connectionProfileSummary(node) : undefined}>
            {isFolder
              ? '--'
              : node.type === 'serial' || node.type === 'svn'
                ? connectionProfileSummary(node)
                : node.host}
          </span>
          <span>{isFolder || node.type === 'serial' || !node.port ? '--' : node.port}</span>
          <span>{isFolder || node.type === 'serial' ? '--' : node.username}</span>
          <span className={`manager-type-badge ${isFolder ? 'is-folder' : ''}`}>
            {isFolder ? t.homeFolderType : node.type.toUpperCase()}
          </span>
          <span>{isFolder ? '--' : node.note || '/'}</span>
          <span className="manager-actions">
            {!isFolder && (
              <button
                aria-label={isDesktopOnlySession(node.type) ? `${t.connect} ${node.type.toUpperCase()}` : t.connect}
                className="manager-icon-action"
                title={isDesktopOnlySession(node.type) ? `${t.connect} ${node.type.toUpperCase()}` : t.connect}
                type="button"
                onMouseDown={stopInteractiveEvent}
                onPointerDown={stopInteractiveEvent}
                onClick={(e) => {
                  e.stopPropagation()
                  // The connect button opens on a single click; ignore the
                  // second click of a double-click.
                  if (e.detail > 1) return
                  onOpenProfile(node.id)
                }}
              >
                <AppIcon name={isDesktopOnlySession(node.type) ? node.type : 'brand'} size={14} />
              </button>
            )}
            {isFolder && (
              <button
                aria-label={t.rename}
                className="manager-icon-action"
                title={t.rename}
                type="button"
                onMouseDown={stopInteractiveEvent}
                onPointerDown={stopInteractiveEvent}
                onClick={(event) => {
                  event.stopPropagation()
                  setEditingFolder({ id: node.id, name: node.name })
                }}
              >
                <AppIcon name="edit" size={14} />
              </button>
            )}
            {!isFolder && (
              <button
                aria-label={t.edit}
                aria-busy={openingProfileId === node.id}
                className="manager-icon-action"
                disabled={openingProfileId !== null}
                title={t.edit}
                type="button"
                onMouseDown={stopInteractiveEvent}
                onPointerDown={stopInteractiveEvent}
                onClick={(e) => {
                  e.stopPropagation()
                  void handleEditProfile(node)
                }}
              >
                <span aria-hidden="true" className="stable-button-icon">
                  {openingProfileId === node.id ? (
                    <span className="button-spinner manager-action-spinner" />
                  ) : (
                    <AppIcon name="edit" size={14} />
                  )}
                </span>
              </button>
            )}
            <button
              aria-label={t.delete}
              className="manager-icon-action danger"
              title={t.delete}
              type="button"
              onMouseDown={stopInteractiveEvent}
              onPointerDown={stopInteractiveEvent}
              onClick={(e) => {
                e.stopPropagation()
                setPendingDelete({
                  kind: isFolder ? 'folder' : 'profile',
                  id: node.id,
                  name: node.name
                })
              }}
            >
              <AppIcon name="trash" size={14} />
            </button>
          </span>
        </div>
        {includeChildren && isFolder && isExpanded && node.children && (
          <div className="folder-children">
            {sortNodes(node.children).map((child) => renderNode(child, depth + 1, options))}
            {node.children.length === 0 && (
              <div className="manager-row empty-folder" style={{ paddingLeft: `${(depth + 1) * 18 + 18}px` }}>
                <span>{t.emptyFolder}</span>
              </div>
            )}
          </div>
        )}
      </div>
    )
  }

  const isSearching = searchQuery.trim().length > 0
  const emptyMessage = isSearching ? t.noMatchingConnections : t.noConnections
  const contextNode = contextMenu ? tree.map.get(contextMenu.nodeId) : null

  const content = (
    <div
      className={`modal-card manager-modal connection-manager-modal connection-profile-manager ${standalone ? 'standalone' : ''} ${inline ? 'manager-inline' : ''}`}
    >
      <div className="connection-manager-header" data-tauri-drag-region={standalone ? 'deep' : undefined}>
        <span className="connection-manager-title">
          <MaterialIcon name="settings_ethernet" className="material-symbols-outlined" />
          <span>{t.connectionManager}</span>
        </span>
        <label className="connection-manager-search">
          <AppIcon name="search" size={14} />
          <Input
            sizeVariant="embedded"
            aria-label={t.filterConnections}
            placeholder={t.filterConnections}
            type="search"
            value={searchQuery}
            onChange={(event) => setSearchQuery(event.target.value)}
          />
        </label>
        {!inline && (
          <div className="connection-manager-header-actions">
            <CloseButton onClick={onClose} />
          </div>
        )}
      </div>
      <div className="connection-manager-layout">
        <aside className="connection-manager-sidebar" aria-label={t.folder}>
          {folderNavItems.map((item) => (
            <button
              key={item.id}
              className={`connection-manager-sidebar-item ${item.id === resolvedActiveFolderId ? 'active' : ''} ${
                item.id === 'all' ? 'root-drop-target' : ''
              } ${item.id === 'all' && dragOverId === 'all' ? 'drag-over' : ''}`}
              type="button"
              data-fileterm-sort-id={item.id}
              data-fileterm-sort-kind={item.id === 'all' ? 'root' : 'folder'}
              onClick={() => setActiveFolderId(item.id)}
              onContextMenu={
                item.id === 'all'
                  ? undefined
                  : (event) => {
                      event.preventDefault()
                      event.stopPropagation()
                      setContextMenu({ nodeId: item.id, position: { x: event.clientX, y: event.clientY } })
                    }
              }
              onDragOver={item.id === 'all' ? handleRootDragOver : undefined}
              onDragLeave={item.id === 'all' ? handleRootDragLeave : undefined}
              onDrop={item.id === 'all' ? handleRootDrop : undefined}
            >
              <span className="connection-manager-sidebar-icon" style={{ paddingLeft: `${item.depth * 12}px` }}>
                <AppIcon name={item.id === 'all' ? 'connections' : 'folder'} size={14} />
              </span>
              <AlignedLabel alignTo="button" className="connection-manager-sidebar-label">
                {item.name}
              </AlignedLabel>
              <AlignedLabel alignTo="button" className="connection-manager-sidebar-count">
                {item.count}
              </AlignedLabel>
            </button>
          ))}
        </aside>
        <section className="connection-manager-main">
          <div className="manager-table connection-manager-table">
            <div className="manager-head">
              <ManagerSortHeader {...headerProps} />
              <span>{managerSortColumnLabel(sort, 'host', t.host)}</span>
              <span>{t.port}</span>
              <span>{t.userColumn}</span>
              <span>{managerSortColumnLabel(sort, 'type', t.type)}</span>
              <span>{t.note}</span>
              <span>{t.actions}</span>
            </div>
            <div className="manager-body connection-manager-body">
              {isCreatingFolder && resolvedActiveFolderId === 'all' && (
                <ManagerInlineFolderRow
                  afterNameCells={[
                    '--',
                    '--',
                    '--',
                    <span className="manager-type-badge is-folder" key="type">
                      {t.homeFolderType}
                    </span>,
                    '--',
                    null
                  ]}
                  placeholder={t.folderName}
                  value={newFolderName}
                  onChange={setNewFolderName}
                  onCommit={onCreateFolder}
                  onDismiss={() => {
                    setIsCreatingFolder(false)
                    setNewFolderName('')
                  }}
                />
              )}
              {sortNodes(visibleNodes).map((node) => renderNode(node, 0, { includeChildren: !isSearching }))}
              {visibleNodes.length === 0 && !(isCreatingFolder && resolvedActiveFolderId === 'all') && (
                <div className="connection-manager-empty">{emptyMessage}</div>
              )}
            </div>
          </div>
          <div className={`connection-manager-floating-drawer ${isActionsExpanded ? 'expanded' : ''}`}>
            <div className="drawer-options-wrapper">
              {onImportConnections ? (
                <>
                  <button
                    className="drawer-option-btn secondary-btn"
                    type="button"
                    onClick={() => {
                      onImportConnections('files')
                      setIsActionsExpanded(false)
                    }}
                  >
                    <MaterialIcon name="upload_file" className="material-symbols-outlined" />
                    <AlignedLabel alignTo="button">{t.importConnections}</AlignedLabel>
                  </button>
                  <button
                    className="drawer-option-btn secondary-btn"
                    type="button"
                    onClick={() => {
                      onImportConnections('folder')
                      setIsActionsExpanded(false)
                    }}
                  >
                    <MaterialIcon name="folder_open" className="material-symbols-outlined" />
                    <AlignedLabel alignTo="button">{t.importFolder}</AlignedLabel>
                  </button>
                </>
              ) : null}
              {onExportConnections ? (
                <button
                  className="drawer-option-btn secondary-btn"
                  type="button"
                  onClick={() => {
                    onExportConnections()
                    setIsActionsExpanded(false)
                  }}
                >
                  <MaterialIcon name="download" className="material-symbols-outlined" />
                  <AlignedLabel alignTo="button">{t.exportConnections}</AlignedLabel>
                </button>
              ) : null}
              <button
                className="drawer-option-btn secondary-btn"
                type="button"
                onClick={() => {
                  setActiveFolderId('all')
                  setIsCreatingFolder(true)
                  setNewFolderName('')
                  setIsActionsExpanded(false)
                }}
              >
                <AppIcon name="folder" size={13} />
                <AlignedLabel alignTo="button">{t.newFolder}</AlignedLabel>
              </button>
              <button
                className="drawer-option-btn primary-btn"
                type="button"
                onClick={() => {
                  onCreate()
                  setIsActionsExpanded(false)
                }}
              >
                <AppIcon name="plus" size={13} />
                <AlignedLabel alignTo="button">{t.newConnection}</AlignedLabel>
              </button>
            </div>
            <button
              className="drawer-trigger-btn"
              type="button"
              onClick={() => setIsActionsExpanded(!isActionsExpanded)}
              aria-label="Expand actions"
            >
              <AppIcon name="plus" size={16} />
            </button>
          </div>
        </section>
      </div>
      {!inline && (
        <div className="connection-manager-footer">
          <span>
            {profiles.length} {t.connectionCountLabel}
          </span>
          <span className="connection-manager-footer-separator"></span>
          <span>
            {folders.length} {t.folderCountLabel}
          </span>
          <span className="connection-manager-footer-spacer"></span>
          <span>{resolvedActiveFolderId === 'all' ? t.allConnections : activeFolderNode?.name}</span>
        </div>
      )}
    </div>
  )

  return (
    <>
      {inline ? (
        content
      ) : standalone ? (
        <div className="manager-window">{content}</div>
      ) : (
        <div className="modal-backdrop">{content}</div>
      )}
      {pendingDelete ? (
        <ConfirmActionDialog
          confirmLabel={t.delete}
          description={formatMessage(
            pendingDelete.kind === 'folder' ? t.deleteConnectionFolderConfirm : t.deleteManagerItemConfirm,
            { name: pendingDelete.name }
          )}
          errorMessage={deleteError}
          isSubmitting={isDeleting}
          onClose={() => {
            if (!deleteInFlightRef.current) {
              setPendingDelete(null)
              setDeleteError(null)
            }
          }}
          onConfirm={() => {
            if (deleteInFlightRef.current) return
            const target = pendingDelete
            deleteInFlightRef.current = true
            setIsDeleting(true)
            setDeleteError(null)
            void Promise.resolve()
              .then(() => (target.kind === 'folder' ? onDeleteFolder(target.id) : onDeleteProfile(target.id)))
              .then((result) => {
                if (result !== false) {
                  setPendingDelete(null)
                }
              })
              .catch((error: unknown) => {
                setDeleteError(error instanceof Error ? error.message : String(error))
              })
              .finally(() => {
                deleteInFlightRef.current = false
                setIsDeleting(false)
              })
          }}
          title={t.delete}
        />
      ) : null}
      {contextMenu && contextNode ? (
        <ContextMenu
          autoFocus={false}
          items={
            contextNode.type === 'folder'
              ? [
                  {
                    label: t.rename,
                    action: () => {
                      setActiveFolderId(contextNode.parentId ?? 'all')
                      setEditingFolder({ id: contextNode.id, name: contextNode.name })
                    }
                  },
                  { separator: true },
                  {
                    label: t.delete,
                    danger: true,
                    action: () => setPendingDelete({ kind: 'folder', id: contextNode.id, name: contextNode.name })
                  }
                ]
              : [
                  { label: t.connect, action: () => onOpenProfile(contextNode.id) },
                  { separator: true },
                  { label: t.edit, action: () => void handleEditProfile(contextNode) },
                  { label: t.copyAndEditConnection, action: () => void handleEditProfile(contextNode, true) },
                  {
                    label: t.delete,
                    danger: true,
                    action: () => setPendingDelete({ kind: 'profile', id: contextNode.id, name: contextNode.name })
                  }
                ]
          }
          onClose={() => setContextMenu(null)}
          position={contextMenu.position}
        />
      ) : null}
    </>
  )
}
