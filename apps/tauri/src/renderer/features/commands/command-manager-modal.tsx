import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import {
  ManagerSortHeader,
  managerSortColumnLabel
} from '../../components/common/manager-sort-header/manager-sort-header'
import { useManagerSort } from '../../hooks/use-manager-sort'
import { sortManagerTreeRows } from '../common/manager-sort-model'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { useState, useMemo, useRef, useEffect, type DragEvent } from 'react'
import type { CommandFolder, CommandTemplate, CommandTemplateInput } from '@fileterm/core'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { ContextMenu } from '../common/context-menu'
import { formatMessage, t } from '../../i18n'
import { CommandEditorModal, emptyCommandForm, toCommandTemplateInput } from './command-editor-modal'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { ManagerInlineFolderRow } from '../common/manager-inline-folder-row'
import { targetsNestedManagerControl } from '../common/manager-interactions'
import { managerDropClass, resolveManagerDropPosition } from '../common/manager-drag'
import { usePointerSortFallback, type PointerSortTarget } from '../../hooks/use-pointer-sort-fallback'

type CommandTreeNode = (CommandFolder & { children: CommandTreeNode[] }) | (CommandTemplate & { children?: never })

export function CommandManagerModal({
  commandFolders,
  commandTemplates,
  onClose,
  onCreateFolder,
  onDeleteFolder,
  onUpdateFolder,
  onUpdateOrder,
  onCreateCommand,
  onUpdateCommand,
  onDeleteCommand,
  standalone = false,
  inline = false,
  onActiveFolderChange
}: {
  commandFolders: CommandFolder[]
  commandTemplates: CommandTemplate[]
  onClose(): void
  onCreateFolder(name: string): Promise<boolean> | boolean | void
  onDeleteFolder(folderId: string): Promise<unknown> | boolean | void
  onUpdateFolder(folderId: string, updates: Partial<CommandFolder>): Promise<boolean> | boolean | void
  onUpdateOrder(id: string, newParentId: string | undefined, newOrder: number): Promise<boolean> | boolean | void
  onCreateCommand(input: CommandTemplateInput): Promise<boolean> | boolean | void
  onUpdateCommand(commandId: string, input: CommandTemplateInput): Promise<boolean> | boolean | void
  onDeleteCommand(commandId: string): Promise<unknown> | boolean | void
  standalone?: boolean
  inline?: boolean
  onActiveFolderChange?(name: string): void
}) {
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(new Set())
  const [activeFolderId, setActiveFolderId] = useState<'all' | string>('all')
  const [searchQuery, setSearchQuery] = useState('')
  const { sort, headerProps } = useManagerSort('fileterm.command-manager.sort', t.connectionManualSort, [
    ['name', t.name],
    ['command', t.commandTemplate],
    ['type', t.type]
  ])
  const sortNodes = (nodes: CommandTreeNode[]) =>
    sortManagerTreeRows(
      nodes,
      sort,
      (node) => node.type === 'command-folder',
      (node, column) => {
        if (column === 'type') return node.type
        if (column === 'command' && node.type === 'command-template') return node.command
        return node.name
      }
    )
  const [draggingId, setDraggingId] = useState<string | null>(null)
  const [dragOverId, setDragOverId] = useState<string | null>(null)
  const [dragPosition, setDragPosition] = useState<'top' | 'bottom' | 'inside' | null>(null)
  const [isCreatingFolder, setIsCreatingFolder] = useState(false)
  const [isActionsExpanded, setIsActionsExpanded] = useState(false)
  const [newFolderName, setNewFolderName] = useState('')
  const [editingFolder, setEditingFolder] = useState<{ id: string; name: string } | null>(null)
  const [editorState, setEditorState] = useState<{ mode: 'create' | 'edit'; commandId?: string } | null>(null)
  const [pendingDelete, setPendingDelete] = useState<
    { kind: 'folder'; id: string; name: string } | { kind: 'command'; id: string; name: string } | null
  >(null)
  const [contextMenu, setContextMenu] = useState<{ nodeId: string; position: { x: number; y: number } } | null>(null)
  const [isDeleting, setIsDeleting] = useState(false)
  const [deleteError, setDeleteError] = useState<string | null>(null)
  const deleteInFlightRef = useRef(false)
  const editorOpenInFlightRef = useRef(false)
  const [renamingFolderId, setRenamingFolderId] = useState<string | null>(null)
  const folderRenameInFlightRef = useRef(false)
  const suppressRowClickRef = useRef(false)
  const dragStateRef = useRef<{
    draggingId: string | null
    targetId: string | null
    position: 'top' | 'bottom' | 'inside' | null
  }>({ draggingId: null, targetId: null, position: null })

  const desktopApi = window.fileterm

  const stopInteractiveEvent = (event: React.SyntheticEvent) => {
    event.stopPropagation()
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
    const current = commandFolders.find((folder) => folder.id === target.id)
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

  const tree = useMemo(() => {
    const items: CommandTreeNode[] = [
      ...commandTemplates.map((command, index) => ({
        ...command,
        order: typeof command.order === 'number' ? command.order : index * 1000
      })),
      ...commandFolders.map((folder, index) => ({
        ...folder,
        order: typeof folder.order === 'number' ? folder.order : (commandTemplates.length + index) * 1000,
        children: []
      }))
    ]

    const roots: CommandTreeNode[] = []
    const map = new Map<string, CommandTreeNode>()

    items.forEach((item) => {
      map.set(item.id, item)
    })

    items.forEach((item) => {
      const parent = item.parentId ? map.get(item.parentId) : undefined
      if (parent?.type === 'command-folder') {
        parent.children.push(item)
      } else {
        roots.push(item)
      }
    })

    const sortNodes = (nodes: CommandTreeNode[]) => {
      nodes.sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
      nodes.forEach((n) => {
        if (n.type === 'command-folder') sortNodes(n.children)
      })
    }
    sortNodes(roots)
    return { roots, map }
  }, [commandTemplates, commandFolders])

  const countCommandsInNodes = (nodes: CommandTreeNode[]): number => {
    return nodes.reduce((total, node) => {
      if (node.type !== 'command-folder') {
        return total + 1
      }
      return total + countCommandsInNodes(node.children)
    }, 0)
  }

  const folderNavItems = useMemo(() => {
    const items: Array<{ id: 'all' | string; name: string; count: number; depth: number }> = [
      { id: 'all', name: t.allCommands, count: commandTemplates.length, depth: 0 }
    ]

    const walkFolders = (nodes: CommandTreeNode[], depth: number) => {
      nodes.forEach((node) => {
        if (node.type !== 'command-folder') {
          return
        }
        items.push({
          id: node.id,
          name: node.name,
          count: countCommandsInNodes(node.children),
          depth
        })
        walkFolders(node.children, depth + 1)
      })
    }

    walkFolders(tree.roots, 0)
    return items
  }, [commandTemplates.length, tree.roots, t.allCommands])

  const activeFolderNode = activeFolderId === 'all' ? null : tree.map.get(activeFolderId)
  const resolvedActiveFolderId = activeFolderNode?.type === 'command-folder' ? activeFolderId : 'all'
  const activeBaseNodes = activeFolderNode?.type === 'command-folder' ? activeFolderNode.children : tree.roots

  useEffect(() => {
    const name = resolvedActiveFolderId === 'all' ? t.allCommands : activeFolderNode?.name || ''
    onActiveFolderChange?.(name)
  }, [resolvedActiveFolderId, activeFolderNode, onActiveFolderChange, t.allCommands])

  const visibleNodes = useMemo(() => {
    const query = searchQuery.trim().toLocaleLowerCase()
    if (!query) {
      return activeBaseNodes
    }

    const matches: CommandTreeNode[] = []
    const walkNodes = (nodes: CommandTreeNode[]) => {
      nodes.forEach((node) => {
        const searchableText =
          node.type === 'command-folder' ? node.name : [node.name, node.command, node.description ?? ''].join(' ')

        if (searchableText.toLocaleLowerCase().includes(query)) {
          matches.push(node)
        }
        if (node.type === 'command-folder') {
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
    return resolveManagerDropPosition(element, clientY, targetNode.type === 'command-folder')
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

    let current: CommandTreeNode | undefined = targetNode
    while (current?.parentId) {
      if (current.parentId === activeDraggingId) return
      current = tree.map.get(current.parentId)
    }

    const targetParent = targetNode.parentId ? tree.map.get(targetNode.parentId) : undefined
    let newParentId = targetParent?.type === 'command-folder' ? targetParent.id : undefined
    const siblings = targetParent?.type === 'command-folder' ? targetParent.children : tree.roots
    let newOrder = targetNode.order ?? 0
    if (activePosition === 'inside' && targetNode.type === 'command-folder') {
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
    // See handleRootDragLeave: Tauri WRY emits nested dragleave events before
    // the drop callback, so React state is only cleared when the drag ends.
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

  const openEditorWindow = async (mode: 'create' | 'edit', commandId?: string) => {
    if (editorOpenInFlightRef.current) return
    if (!desktopApi) {
      setEditorState({ mode, commandId })
      return
    }
    editorOpenInFlightRef.current = true
    try {
      await desktopApi.openCommandFormWindow(mode, commandId)
    } catch (error) {
      console.error('Failed to open command editor:', error)
    } finally {
      editorOpenInFlightRef.current = false
    }
  }

  const openContextMenu = (event: React.MouseEvent<HTMLElement>, nodeId: string) => {
    if (targetsNestedManagerControl(event)) return
    event.preventDefault()
    event.stopPropagation()
    setContextMenu({ nodeId, position: { x: event.clientX, y: event.clientY } })
  }

  const editorInitialValue =
    editorState?.mode === 'edit'
      ? (() => {
          const command = commandTemplates.find((item) => item.id === editorState.commandId)
          return command ? toCommandTemplateInput(command) : emptyCommandForm
        })()
      : emptyCommandForm

  const renderNode = (node: CommandTreeNode, depth: number, options: { includeChildren?: boolean } = {}) => {
    const includeChildren = options.includeChildren ?? true
    const isFolder = node.type === 'command-folder'
    const isExpanded = expandedFolders.has(node.id)
    const isDragOver = dragOverId === node.id
    const isDragging = draggingId === node.id

    const dropClass = managerDropClass(isDragOver, dragPosition)

    return (
      <div key={node.id}>
        <div
          className={`manager-row ${isFolder ? 'folder-row' : ''} ${dropClass} ${isDragging ? 'dragging' : ''}`}
          data-fileterm-sort-id={node.id}
          data-fileterm-sort-kind={isFolder ? 'folder' : 'command'}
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
            openEditorWindow('edit', node.id)
          }}
          onContextMenu={(event) => openContextMenu(event, node.id)}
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
            openEditorWindow('edit', node.id)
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
                <AppIcon name="brand" size={14} />
              </span>
            )}
            {isFolder && editingFolder?.id === node.id ? (
              <input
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
          <span>
            {isFolder ? (
              '--'
            ) : (
              <code
                style={{
                  fontSize: 'var(--ui-font-size-11px, 11px)',
                  opacity: 0.8,
                  whiteSpace: 'nowrap',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                  display: 'block'
                }}
              >
                {node.command}
              </code>
            )}
          </span>
          <span>{isFolder ? '--' : node.description || '/'}</span>
          <span className="manager-actions">
            {!isFolder && (
              <button
                aria-label={t.edit}
                className="manager-icon-action"
                title={t.edit}
                type="button"
                onMouseDown={stopInteractiveEvent}
                onPointerDown={stopInteractiveEvent}
                onClick={(e) => {
                  e.stopPropagation()
                  openEditorWindow('edit', node.id)
                }}
              >
                <AppIcon name="edit" size={14} />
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
                  kind: isFolder ? 'folder' : 'command',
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
  const emptyMessage = isSearching ? t.noMatchingCommands : t.commandEmpty
  const contextNode = contextMenu ? tree.map.get(contextMenu.nodeId) : null

  const content = (
    <div
      className={`modal-card manager-modal connection-manager-modal command-manager-modal ${standalone ? 'standalone' : ''} ${inline ? 'manager-inline' : ''}`}
    >
      <div className="connection-manager-header" data-tauri-drag-region={standalone ? 'deep' : undefined}>
        <span className="connection-manager-title">
          <MaterialIcon name="terminal" className="material-symbols-outlined" />
          <span>{t.commandManager}</span>
        </span>
        <label className="connection-manager-search">
          <AppIcon name="search" size={14} />
          <input
            aria-label={t.filterCommands}
            placeholder={t.filterCommands}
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
        <aside className="connection-manager-sidebar" aria-label={t.commandCategory}>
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
              onContextMenu={item.id === 'all' ? undefined : (event) => openContextMenu(event, item.id)}
              onDragOver={item.id === 'all' ? handleRootDragOver : undefined}
              onDragLeave={item.id === 'all' ? handleRootDragLeave : undefined}
              onDrop={item.id === 'all' ? handleRootDrop : undefined}
            >
              <span className="connection-manager-sidebar-icon" style={{ paddingLeft: `${item.depth * 12}px` }}>
                <AppIcon name={item.id === 'all' ? 'brand' : 'folder'} size={14} />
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
          <div className="manager-table connection-manager-table command-manager-table">
            <div className="manager-head">
              <ManagerSortHeader {...headerProps} />
              <span>{managerSortColumnLabel(sort, 'command', t.commandTemplate)}</span>
              <span>{t.description}</span>
              <span>{t.actions}</span>
            </div>
            <div className="manager-body connection-manager-body">
              {isCreatingFolder && resolvedActiveFolderId === 'all' && (
                <ManagerInlineFolderRow
                  afterNameCells={['--', '--', null]}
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
                  openEditorWindow('create')
                  setIsActionsExpanded(false)
                }}
              >
                <AppIcon name="plus" size={13} />
                <AlignedLabel alignTo="button">{t.newCommand}</AlignedLabel>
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
            {commandTemplates.length} {t.commandCountLabel}
          </span>
          <span className="connection-manager-footer-separator"></span>
          <span>
            {commandFolders.length} {t.folderCountLabel}
          </span>
          <span className="connection-manager-footer-spacer"></span>
          <span>{resolvedActiveFolderId === 'all' ? t.allCommands : activeFolderNode?.name}</span>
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
      {editorState ? (
        <CommandEditorModal
          folders={commandFolders}
          mode={editorState.mode}
          initialValue={editorInitialValue}
          onClose={() => setEditorState(null)}
          onSubmit={async (input) => {
            const result =
              editorState.mode === 'edit' && editorState.commandId
                ? await onUpdateCommand(editorState.commandId, input)
                : await onCreateCommand(input)
            if (result !== false) {
              setEditorState(null)
            }
            return result
          }}
        />
      ) : null}
      {pendingDelete ? (
        <ConfirmActionDialog
          confirmLabel={t.delete}
          description={formatMessage(
            pendingDelete.kind === 'folder' ? t.deleteCommandFolderConfirm : t.deleteManagerItemConfirm,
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
              .then(() => (target.kind === 'folder' ? onDeleteFolder(target.id) : onDeleteCommand(target.id)))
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
            contextNode.type === 'command-folder'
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
                  { label: t.edit, action: () => openEditorWindow('edit', contextNode.id) },
                  { separator: true },
                  {
                    label: t.delete,
                    danger: true,
                    action: () => setPendingDelete({ kind: 'command', id: contextNode.id, name: contextNode.name })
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
