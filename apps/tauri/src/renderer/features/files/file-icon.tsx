import { memo } from 'react'
import { useFileIconTheme } from '../../app/file-icon-theme'
import { fileIcons } from '../../../../../../assets/ui/file-icons/openai'
import { jetBrainsFileIcon } from './jetbrains-file-icon'
import { monochromeFileIcon } from './file-kind'
import './file-icon.css'

// Keep the optional SVGs out of the default JS bundle. Only visible file types load an image.
const icons = import.meta.glob<string>('../../../../../../assets/ui/file-icons/jetbrains/*/*.svg', {
  eager: true,
  query: '?no-inline',
  import: 'default'
})

interface FileIconProps {
  name: string
  folder?: boolean
  expanded?: boolean
  size?: number
  className?: string
}

export const FileIcon = memo(function FileIcon({
  name,
  folder = false,
  expanded,
  size = 14,
  className
}: FileIconProps) {
  const theme = useFileIconTheme()
  const leaf = name.split(/[/\\]/).at(-1) ?? ''
  const props = {
    className: ['ft-file-icon', theme === 'fileterm' && 'is-fileterm', className].filter(Boolean).join(' '),
    width: size,
    height: size,
    'aria-hidden': true
  }
  if (theme !== 'fileterm') {
    const key = jetBrainsFileIcon(leaf, folder, theme)
    const src = key && icons['../../../../../../assets/ui/file-icons/jetbrains/' + key]
    if (src) return <img {...props} src={src} alt="" draggable={false} />
  }
  const kind = folder ? (expanded ? 'FolderOpen' : 'Folder') : monochromeFileIcon(leaf)
  const icon = fileIcons[kind]
  const rule = 'fillRule' in icon ? icon.fillRule : undefined
  return (
    <svg {...props} viewBox={icon.viewBox} fill="currentColor">
      <path d={icon.d} fillRule={rule} clipRule={rule} />
    </svg>
  )
})
