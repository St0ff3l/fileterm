import type { CreateProfileInput, SshHostVerificationRequest } from '@fileterm/core'
import { normalizeConnectionHost } from '@fileterm/shared'

/** Testing can write an accepted host key back into the otherwise unchanged draft. */
export function matchesTestedForm(tested: CreateProfileInput | null, form: CreateProfileInput): boolean {
  if (!tested || tested === form) return tested === form
  const fingerprint = form.type === 'rdp' ? 'rdpFingerprint' : 'trustedHostFingerprint'
  if (!form[fingerprint] || form[fingerprint] === tested[fingerprint]) return false
  const fields = Object.keys({ ...tested, ...form }) as (keyof CreateProfileInput)[]
  return fields.every((key) => key === fingerprint || tested[key] === form[key])
}

function sshEndpointMatches(form: CreateProfileInput, host: string, port: number): boolean {
  return (
    (form.type === 'ssh' || form.type === 'sftp') &&
    normalizeConnectionHost(form.host) === normalizeConnectionHost(host) &&
    (Number(form.port) || 22) === port
  )
}

/** Carry an acknowledged test decision into the form that will be saved.
 * A new profile has no durable id yet, so the SSH worker cannot save its key.
 */
export function acceptConnectionTestHostTrust(
  form: CreateProfileInput,
  request: SshHostVerificationRequest,
  editingProfileId: string | null
): CreateProfileInput {
  if (request.protocol === 'rdp') {
    if (
      !request.tabId.startsWith('connection-test-') ||
      (request.profileId && request.profileId !== editingProfileId) ||
      form.type !== 'rdp' ||
      normalizeConnectionHost(form.host) !== normalizeConnectionHost(request.host) ||
      (Number(form.port) || 3389) !== request.port
    ) {
      return form
    }
    return { ...form, rdpFingerprint: request.fingerprint }
  }

  if (
    !request.tabId.startsWith('connection-test-') ||
    request.authenticationTarget === 'jump-host' ||
    request.profileId !== (editingProfileId ?? '') ||
    !sshEndpointMatches(form, request.host, request.port)
  )
    return form

  return { ...form, trustedHostFingerprint: request.fingerprint }
}

/** Editing the destination must not carry a previously accepted key with it. */
export function invalidateChangedConnectionHostTrust(
  previous: CreateProfileInput,
  next: CreateProfileInput
): CreateProfileInput {
  if (
    previous.type === 'rdp' &&
    next.type === 'rdp' &&
    previous.rdpFingerprint &&
    next.rdpFingerprint === previous.rdpFingerprint &&
    (normalizeConnectionHost(previous.host) !== normalizeConnectionHost(next.host) ||
      (Number(previous.port) || 3389) !== (Number(next.port) || 3389))
  ) {
    return { ...next, rdpFingerprint: '' }
  }

  if (
    (previous.type === 'ssh' || previous.type === 'sftp') &&
    previous.trustedHostFingerprint &&
    next.trustedHostFingerprint === previous.trustedHostFingerprint &&
    (!sshEndpointMatches(next, previous.host, Number(previous.port) || 22) ||
      next.jumpProfileId !== previous.jumpProfileId ||
      JSON.stringify(next.jumpProfileIds ?? []) !== JSON.stringify(previous.jumpProfileIds ?? []))
  )
    return { ...next, trustedHostFingerprint: '' }

  return next
}
