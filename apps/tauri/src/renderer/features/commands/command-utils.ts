import type { CommandFolder, CommandTemplate } from '@fileterm/core'

const commandParamPattern = /\[p#(\d+)\]/g

export function sortByOrder<T extends { order?: number; name: string }>(items: T[]) {
  return [...items].sort((left, right) => {
    const orderDelta = (left.order ?? 0) - (right.order ?? 0)
    return orderDelta !== 0 ? orderDelta : left.name.localeCompare(right.name)
  })
}

export function extractCommandParams(command: string) {
  const matches = command.matchAll(commandParamPattern)
  const seen = new Set<number>()

  for (const match of matches) {
    seen.add(Number(match[1]))
  }

  return [...seen].sort((left, right) => left - right)
}

export function renderCommandPreview(command: string, values: Record<number, string>, keepEmptyParams: boolean) {
  return command.replace(commandParamPattern, (placeholder, digits: string) => {
    const index = Number(digits)
    const value = index > 0 ? values[index] : undefined
    return value || (keepEmptyParams ? placeholder : '')
  })
}

export function groupCommands(folders: CommandFolder[], templates: CommandTemplate[]) {
  const sortedFolders = sortByOrder(folders)
  const sortedTemplates = sortByOrder(templates)

  return sortedFolders.map((folder) => ({
    folder,
    templates: sortedTemplates.filter((template) => template.parentId === folder.id)
  }))
}

export function commandTemplatesForFolder(templates: CommandTemplate[], folderId: string) {
  if (folderId === 'all') return sortByOrder(templates)
  return sortByOrder(
    templates.filter((template) => (folderId === 'ungrouped' ? !template.parentId : template.parentId === folderId))
  )
}
