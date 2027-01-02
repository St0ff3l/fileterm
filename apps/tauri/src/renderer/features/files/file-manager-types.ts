import type { Dispatch, MutableRefObject, SetStateAction } from 'react'
import type { LocalFileItem, RemoteFileItem } from '@fileterm/core'
import type { FileDropTarget } from './file-drop-target'

export type FilePane = 'local' | 'remote'

export type InternalFileDrag = {
  sourcePane: FilePane
  items: Array<LocalFileItem | RemoteFileItem>
  startX: number
  startY: number
  pointerId: number
  scopeRevision: number
  active: boolean
}

export type InternalFileDragPreview = {
  items: InternalFileDrag['items']
  x: number
  y: number
  target: FileDropTarget | null
  targetHint: string | null
}

export type FileContextMenuState = {
  pane: FilePane
  x: number
  y: number
  path: string | null
}

export type StringListSetter = Dispatch<SetStateAction<string[]>>

export type BooleanRef = MutableRefObject<boolean>
