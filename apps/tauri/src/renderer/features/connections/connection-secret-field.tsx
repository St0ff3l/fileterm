import { Input } from '../../components/common/input/input'
import { PasswordToggle } from '../../components/common/input/password-toggle'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useEffect, useState } from 'react'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import './connection-secret-field.css'

export function ConnectionSecretField({
  id,
  label,
  value,
  hasSavedValue,
  canClear,
  autoFocus = false,
  fullWidth = false,
  inline = false,
  optional = false,
  disabled = false,
  annotation,
  annotationTitle,
  onChange,
  onClear,
  onUndo
}: {
  id: string
  label: string
  value: string | null | undefined
  hasSavedValue: boolean
  canClear: boolean
  autoFocus?: boolean
  fullWidth?: boolean
  inline?: boolean
  optional?: boolean
  disabled?: boolean
  annotation?: string
  annotationTitle?: string
  onChange(value: string): void
  onClear(): void
  onUndo(): void
}) {
  const [isVisible, setIsVisible] = useState(false)
  const markedForClear = canClear && hasSavedValue && value === null
  const showClearButton = canClear && hasSavedValue && !markedForClear

  useEffect(() => {
    if (!value || disabled) setIsVisible(false)
  }, [disabled, value])

  const labelAnnotations = (
    <>
      {annotation ? (
        <span className="ssh-secret-field__optional" id={`${id}-annotation`} title={annotationTitle}>
          {annotation}
        </span>
      ) : null}
      {optional ? <span className="ssh-secret-field__optional">{t.optionalField}</span> : null}
    </>
  )

  const labelContent = inline ? (
    <>
      {label}:{labelAnnotations}
    </>
  ) : (
    <>
      {label}
      {labelAnnotations}:
    </>
  )

  const actionControl = showClearButton ? (
    <button
      className="ssh-secret-field__clear"
      type="button"
      onClick={onClear}
      title={t.clearSavedSecret.replace('{label}', label)}
    >
      <AppIcon name="trash" size={13} />
      <AlignedLabel alignTo="button">{t.clearSavedSecretCompact}</AlignedLabel>
    </button>
  ) : markedForClear ? (
    <span className="ssh-secret-field__cleared" title={t.secretMarkedForClear.replace('{label}', label)}>
      {t.secretMarkedForClearCompact}
      <button className="ssh-secret-field__undo" type="button" onClick={onUndo}>
        <AlignedLabel alignTo="button">{t.undoClearSavedPassword}</AlignedLabel>
      </button>
    </span>
  ) : null

  const inputWrap = (
    <div className="ssh-secret-field__input-wrap">
      <Input
        sizeVariant="embedded"
        id={id}
        aria-describedby={annotation ? `${id}-annotation` : undefined}
        autoComplete="new-password"
        autoFocus={autoFocus}
        disabled={disabled || markedForClear}
        placeholder={
          markedForClear
            ? t.secretMarkedForClear.replace('{label}', label)
            : hasSavedValue
              ? t.savedSecretPlaceholder.replace('{label}', label)
              : t.secretPlaceholder.replace('{label}', label)
        }
        type={isVisible ? 'text' : 'password'}
        value={value ?? ''}
        onChange={(event) => onChange(event.target.value)}
      />
      <PasswordToggle
        visible={isVisible}
        aria-label={isVisible ? t.hideSecret.replace('{label}', label) : t.showSecret.replace('{label}', label)}

        className="ssh-secret-field__toggle"
        disabled={disabled || markedForClear}

        onClick={() => setIsVisible((visible) => !visible)}
        title={isVisible ? t.hideSecret.replace('{label}', label) : t.showSecret.replace('{label}', label)}
      />
    </div>
  )

  return (
    <div className={`ssh-secret-field${fullWidth ? ' span-2' : ''}${inline ? ' ssh-secret-field--inline' : ''}`}>
      {inline ? (
        <>
          <label className="ssh-secret-field__label" htmlFor={id}>
            <span>{labelContent}</span>
          </label>
          <div className="ssh-secret-field__control">
            {inputWrap}
            {actionControl}
          </div>
        </>
      ) : (
        <>
          <div className="ssh-secret-field__header">
            <label htmlFor={id}>{labelContent}</label>
            {actionControl}
          </div>
          {inputWrap}
        </>
      )}
    </div>
  )
}
