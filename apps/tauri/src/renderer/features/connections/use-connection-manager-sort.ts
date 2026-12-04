import { useManagerSort } from '../../hooks/use-manager-sort'
import { t } from '../../i18n'

export function useConnectionManagerSort() {
  return useManagerSort('fileterm.connection-manager.sort', t.connectionManualSort, [
    ['name', t.name],
    ['host', t.host],
    ['type', t.type]
  ])
}
