import type { ConnectionFolder, ConnectionProfile } from '@fileterm/core'

export type ConnectionTreeNode =
  (ConnectionFolder & { children: ConnectionTreeNode[] }) | (ConnectionProfile & { children?: never })

export function buildConnectionTree(profiles: ConnectionProfile[], folders: ConnectionFolder[]) {
  const items: ConnectionTreeNode[] = [
    ...profiles.map((profile, index) => ({
      ...profile,
      order: typeof profile.order === 'number' ? profile.order : index * 1000
    })),
    ...folders.map((folder, index) => ({
      ...folder,
      order: typeof folder.order === 'number' ? folder.order : (profiles.length + index) * 1000,
      children: []
    }))
  ]

  const roots: ConnectionTreeNode[] = []
  const map = new Map<string, ConnectionTreeNode>()

  items.forEach((item) => {
    map.set(item.id, item)
  })

  items.forEach((item) => {
    const parent = item.parentId ? map.get(item.parentId) : undefined
    if (parent?.type === 'folder') {
      parent.children.push(item)
    } else {
      roots.push(item)
    }
  })

  const sortNodes = (nodes: ConnectionTreeNode[]) => {
    nodes.sort((left, right) => (left.order ?? 0) - (right.order ?? 0))
    nodes.forEach((node) => {
      if (node.type === 'folder') sortNodes(node.children)
    })
  }
  sortNodes(roots)

  return { roots, map }
}

export function flattenConnectionProfiles(nodes: ConnectionTreeNode[], sort = 'manual') {
  const profiles: ConnectionProfile[] = []

  const visit = (items: ConnectionTreeNode[]) => {
    sortConnectionNodes(items, sort).forEach((item) => {
      if (item.type === 'folder') {
        visit(item.children)
      } else {
        profiles.push(item)
      }
    })
  }

  visit(nodes)
  return profiles
}

export function connectionFolderOptions(nodes: ConnectionTreeNode[]) {
  const options: { value: string; label: string }[] = []

  const visit = (items: ConnectionTreeNode[], prefix: string) => {
    for (const item of items) {
      if (item.type !== 'folder') continue
      const label = prefix + item.name
      options.push({ value: item.id, label })
      visit(item.children, label + ' / ')
    }
  }

  visit(nodes, '')
  return options
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' })

export function sortConnectionNodes(nodes: ConnectionTreeNode[], sort: string) {
  if (sort === 'manual') return nodes
  const byHost = sort.startsWith('host')
  const direction = sort.endsWith('desc') ? -1 : 1
  return [...nodes].sort((left, right) => {
    if (sort.startsWith('type-')) return direction * collator.compare(left.type, right.type)
    if (left.type === 'folder') return right.type === 'folder' ? 0 : -1
    if (right.type === 'folder') return 1
    const leftValue = byHost ? left.host : left.name
    const rightValue = byHost ? right.host : right.name
    if (!leftValue) return rightValue ? 1 : 0
    if (!rightValue) return -1
    return direction * collator.compare(leftValue, rightValue)
  })
}
