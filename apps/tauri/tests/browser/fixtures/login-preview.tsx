import React from 'react'
import { SshCredentialsModal } from '../../../src/renderer/features/connections/ssh-credentials-modal'
import { t } from '../../../src/renderer/i18n'
import fixture from '../../../../gpui/src/visual/login_regions.json'

export function loginApi(id: string) {
  const { key } = fixture
  return {
    platform: 'darwin',
    isDesktop: true,
    listSshKeys: async () => (id.endsWith('-selected') ? [key] : []),
    onSshKeysChanged: () => () => {},
    selectSshKeyFile: async () => ({
      sourcePath: '/fixture/' + key.name,
      fileName: key.name,
      existingKey: id.endsWith('-duplicate') ? key : undefined
    }),
    importSshKey: async () => {
      if (id.endsWith('-import-error')) throw new Error(fixture.error)
      if (id.endsWith('-import-busy')) return new Promise(() => {})
      return { key, duplicate: id.endsWith('-existing') }
    }
  }
}

export function LoginPreview({ id }: { id: string }) {
  const state = id.slice('ssh-login-'.length)
  const errors = {
    'missing-user': t.sshAuthPromptUsernameRequired,
    'missing-password': t.sshAuthPromptPasswordRequired,
    'missing-key': t.privateKeyChooseImported
  }
  return (
    <SshCredentialsModal
      request={{ ...fixture.request, ...fixture.overrides[state] }}
      isSubmitting={state === 'busy'}
      errorMessage={errors[state]}
      onCancel={() => {}}
      onSubmit={() => {}}
    />
  )
}
