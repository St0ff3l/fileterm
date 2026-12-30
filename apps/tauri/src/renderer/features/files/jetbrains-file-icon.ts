import type { ResolvedFileIconTheme } from '../../app/file-icon-theme'
import themes from '../../../../../../assets/ui/file-icons/jetbrains.json'

function lookup(mapping: Record<string, string>, key: string) {
  return Object.hasOwn(mapping, key) ? mapping[key] : undefined
}

export function jetBrainsFileIcon(name: string, folder: boolean, theme: Exclude<ResolvedFileIconTheme, 'fileterm'>) {
  const icons = themes[theme]
  const key = name.toLowerCase()
  if (folder) return lookup(icons.folderNames, key) ?? icons.folder
  const exact = lookup(icons.fileNames, key)
  if (exact) return exact
  // Prefer compound suffixes like test.ts and env.production.local over the final extension.
  for (let dot = key.indexOf('.'); dot >= 0; dot = key.indexOf('.', dot + 1)) {
    const match = lookup(icons.fileExtensions, key.slice(dot + 1))
    if (match) return match
  }
}
