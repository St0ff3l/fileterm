import { useCallback, useSyncExternalStore } from 'react'
import { t } from '../i18n'

const managerSortChanged = 'fileterm:manager-sort-changed'

export function useManagerSort(
  storageKey: string,
  defaultLabel: string,
  columns: Array<[string, string]>,
  extraOptions: Array<{ value: string; label: string }> = []
) {
  const options = [
    { value: 'manual', label: defaultLabel },
    ...extraOptions,
    ...columns.flatMap(([column, label]) => [
      { value: `${column}-asc`, label: `${label} ↑` },
      { value: `${column}-desc`, label: `${label} ↓` }
    ])
  ]
  const subscribe = useCallback(
    (onChange: () => void) => {
      const onStorage = (event: StorageEvent) => {
        if (event.key === storageKey || event.key === null) onChange()
      }
      const onLocalChange = (event: Event) => {
        if ((event as CustomEvent<string>).detail === storageKey) onChange()
      }
      window.addEventListener('storage', onStorage)
      window.addEventListener(managerSortChanged, onLocalChange)
      return () => {
        window.removeEventListener('storage', onStorage)
        window.removeEventListener(managerSortChanged, onLocalChange)
      }
    },
    [storageKey]
  )
  const preference = useSyncExternalStore(
    subscribe,
    () => localStorage.getItem(storageKey),
    () => null
  )
  const selected = options.find(({ value }) => value === preference) ?? options[0]

  return {
    sort: selected.value,
    headerProps: {
      value: selected.value,
      options,
      ariaLabel: `${t.managerSort} · ${selected.label}`,
      onChange(value: string) {
        localStorage.setItem(storageKey, value)
        window.dispatchEvent(new CustomEvent(managerSortChanged, { detail: storageKey }))
      }
    }
  }
}
