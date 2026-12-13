import type { ComponentProps } from 'react'
import { t } from '../../../i18n'
import { DropdownSelect } from '../dropdown-select/dropdown-select'
import './manager-sort-header.css'

export function ManagerSortHeader({
  value,
  options,
  onChange,
  ariaLabel
}: Pick<ComponentProps<typeof DropdownSelect>, 'value' | 'options' | 'onChange' | 'ariaLabel'>) {
  return (
    <DropdownSelect
      ariaLabel={ariaLabel}
      className="manager-sort-header"
      forceCustomMenu
      menuWidth="auto"
      options={options}
      onChange={onChange}
      renderValue={() => managerSortColumnLabel(value, 'name', t.name)}
      value={value}
    />
  )
}

export function managerSortColumnLabel(sort: string, column: string, label: string) {
  if (sort === `${column}-asc`) return `${label} ↑`
  if (sort === `${column}-desc`) return `${label} ↓`
  return label
}
