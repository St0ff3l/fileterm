import './toggle-switch.css'

export interface ToggleSwitchProps {
  checked: boolean
  disabled?: boolean
  label: string
  className?: string
  onChange: (next: boolean) => void
}

export function ToggleSwitch({ checked, disabled, label, className, onChange }: ToggleSwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className={['ft-toggle-switch', checked ? 'is-checked' : '', className].filter(Boolean).join(' ')}
      onClick={() => onChange(!checked)}
    >
      <span className="ft-toggle-switch-thumb" />
    </button>
  )
}
