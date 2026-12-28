import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { CloseButton } from '../common/close-button'
import { t } from '../../i18n'

export function ConflictResolutionModal({
  name,
  onClose,
  onResolve
}: {
  name: string
  onClose(): void
  onResolve(choice: 'skip' | 'keep-both' | 'replace'): void
}) {
  return (
    <div className="modal-backdrop">
      <div className="modal-card conflict-resolution-modal">
        <div className="modal-header">
          <span>{t.conflictDialogTitle}</span>
          <CloseButton onClick={onClose} />
        </div>
        <div className="file-action-description">{t.conflictDialogDescription}</div>
        <div className="conflict-resolution-name">{name}</div>
        <div className="conflict-resolution-actions">
          <button className="flat-button" onClick={() => onResolve('skip')} type="button">
            <AlignedLabel alignTo="button">{t.conflictSkip}</AlignedLabel>
          </button>
          <button className="flat-button" onClick={() => onResolve('keep-both')} type="button">
            <AlignedLabel alignTo="button">{t.conflictKeepBoth}</AlignedLabel>
          </button>
          <button className="primary-button" onClick={() => onResolve('replace')} type="button">
            <AlignedLabel alignTo="button">{t.conflictReplace}</AlignedLabel>
          </button>
        </div>
      </div>
    </div>
  )
}
