import type { RemoteFileItem } from '@fileterm/core'

export type FileManagerScope = {
  identity: readonly (string | boolean | undefined | null)[]
  localItems: RemoteFileItem[]
  remoteItems: RemoteFileItem[]
}

function sameItems(left: RemoteFileItem[], right: RemoteFileItem[]) {
  return (
    left === right ||
    (left.length === right.length &&
      left.every((item, index) => {
        const other = right[index]
        return (
          item.path === other.path &&
          item.name === other.name &&
          item.type === other.type &&
          item.isSymlink === other.isSymlink &&
          item.modified === other.modified &&
          item.size === other.size &&
          item.permission === other.permission &&
          item.ownerGroup === other.ownerGroup
        )
      }))
  )
}

export function sameFileManagerScope(left: FileManagerScope, right: FileManagerScope) {
  return (
    left.identity.every((value, index) => value === right.identity[index]) &&
    sameItems(left.localItems, right.localItems) &&
    sameItems(left.remoteItems, right.remoteItems)
  )
}
