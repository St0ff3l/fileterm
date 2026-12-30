import type { AppIconVariant, FileTermDesktopApi } from '@fileterm/core'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { SelectionControl } from '../../../common/selection-control'
import type { LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import dockGlassLight from '../../../../../../../../assets/ui/app-icons/dock-glass-light.png'
import dockGlassDark from '../../../../../../../../assets/ui/app-icons/dock-glass-dark.png'
import dockFolderParallel from '../../../../../../../../assets/ui/app-icons/dock-folder-parallel.png'
import dockFolderPocket from '../../../../../../../../assets/ui/app-icons/dock-folder-pocket.png'
import dockFolderStack from '../../../../../../../../assets/ui/app-icons/dock-folder-stack.png'
import dockFolderStraight from '../../../../../../../../assets/ui/app-icons/dock-folder-straight.png'
import platformGlassLight from '../../../../../../../../assets/platform/icons/app/shared/glass-light-512.png'
import platformGlassDark from '../../../../../../../../assets/platform/icons/app/shared/glass-dark-512.png'
import platformFolderParallel from '../../../../../../../../assets/platform/icons/app/shared/folder-parallel-512.png'
import platformFolderPocket from '../../../../../../../../assets/platform/icons/app/shared/folder-pocket-512.png'
import platformFolderStack from '../../../../../../../../assets/platform/icons/app/shared/folder-stack-512.png'
import platformFolderStraight from '../../../../../../../../assets/platform/icons/app/shared/folder-straight-512.png'
import dockClassic from '../../../../../../../../assets/ui/app-icons/dock-classic.png'
import dockMaterial from '../../../../../../../../assets/ui/app-icons/dock-material.png'
import dockClean from '../../../../../../../../assets/ui/app-icons/dock-clean.png'
import platformClassic from '../../../../../../../../assets/platform/icons/app/shared/classic-512.png'
import platformMaterial from '../../../../../../../../assets/platform/icons/app/shared/material-512.png'
import platformClean from '../../../../../../../../assets/platform/icons/app/shared/clean-512.png'

type AppIconPickerContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  appIcon: AppIconVariant
  isSavingAppIcon: boolean
  appIconPreferenceError: string | null
  setAppIconPreference(nextValue: AppIconVariant): void
}

export function AppIconPicker() {
  const { t, desktopApi, appIcon, isSavingAppIcon, appIconPreferenceError, setAppIconPreference } =
    useSettingsModalContext<AppIconPickerContext>()
  if (!desktopApi || !['darwin', 'win32', 'linux'].includes(desktopApi.platform)) return null
  const appIconHint =
    desktopApi.platform === 'win32'
      ? t.appIconHintWindows
      : desktopApi.platform === 'linux'
        ? t.appIconHintLinux
        : t.appIconHintMac
  const mac = desktopApi.platform === 'darwin'
  const iconGroups = [
    {
      title: t.appIconGlass,
      items: [
        { value: 'glass-light', label: t.appIconGlassLight, src: mac ? dockGlassLight : platformGlassLight },
        { value: 'glass-dark', label: t.appIconGlassDark, src: mac ? dockGlassDark : platformGlassDark }
      ]
    },
    {
      title: t.appIconNew,
      items: [
        {
          value: 'folder-straight',
          label: t.appIconFolderStraight,
          src: mac ? dockFolderStraight : platformFolderStraight
        },
        {
          value: 'folder-stack',
          label: t.appIconFolderStack,
          src: mac ? dockFolderStack : platformFolderStack
        },
        {
          value: 'folder-parallel',
          label: t.appIconFolderParallel,
          src: mac ? dockFolderParallel : platformFolderParallel
        },
        { value: 'folder-pocket', label: t.appIconFolderPocket, src: mac ? dockFolderPocket : platformFolderPocket }
      ]
    },
    {
      title: t.appIconLegacy,
      items: [
        { value: 'classic', label: t.appIconClassic, src: mac ? dockClassic : platformClassic },
        { value: 'material', label: t.appIconMaterial, src: mac ? dockMaterial : platformMaterial },
        { value: 'clean', label: t.appIconClean, src: mac ? dockClean : platformClean }
      ]
    }
  ] as const

  const selected = iconGroups.flatMap((group) => [...group.items]).find((icon) => icon.value === appIcon)

  return (
    <div className="app-icon-settings">
      <div className="app-icon-settings__copy">
        <h4>
          {t.appIcon}
          <span>{selected?.label}</span>
        </h4>
        <p className="settings-tools-hint">{appIconHint}</p>
      </div>
      <div role="radiogroup" aria-label={t.appIcon} aria-busy={isSavingAppIcon} className="app-icon-picker">
        {iconGroups.map((group) => (
          <div key={group.title} className="app-icon-picker__group" role="group" aria-label={group.title}>
            <span aria-hidden="true">{group.title}</span>
            <div className="app-icon-picker__row">
              {group.items.map((icon) => (
                <label key={icon.value} className="app-icon-picker__option" title={icon.label}>
                  <SelectionControl
                    type="radio"
                    name="app-icon-variant"
                    value={icon.value}
                    aria-label={icon.label}
                    checked={appIcon === icon.value}
                    onChange={() => setAppIconPreference(icon.value)}
                  />
                  <span className="app-icon-picker__frame">
                    <img alt="" draggable={false} src={icon.src} />
                  </span>
                </label>
              ))}
            </div>
          </div>
        ))}
      </div>
      <FeedbackBubble message={appIconPreferenceError} sourceKey="settings.interface.app-icon" tone="error" />
    </div>
  )
}
