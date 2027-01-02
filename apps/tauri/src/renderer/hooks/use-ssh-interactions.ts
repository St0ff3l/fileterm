import { useCallback, useEffect, useRef, useState } from 'react'
import type {
  FileTermDesktopApi,
  SshCredentialsPromptRequest,
  SshCredentialsInput,
  SshHostVerificationRequest,
  SshKeyboardInteractiveRequest,
  SshInteractionRequest,
  SshInteractionResponse,
  SshKeyPassphrasePromptRequest
} from '@fileterm/core'
import { t } from '../i18n'
import {
  clearSshInteractionFlow,
  clearSshInteractionsForTab,
  createSshInteractionQueue,
  enqueueSshInteraction,
  getActiveSshInteraction,
  removeSshInteraction
} from './ssh-interaction-queue'

export type UseSshInteractionsOptions = {
  desktopApi?: FileTermDesktopApi
  isMainWorkspaceWindow?: boolean
  isConnectionFormWindow?: boolean
  onHostTrustAccepted?(request: SshHostVerificationRequest): void
  onCanceled?(tabId: string): void
  onError(scope: string, error: unknown): void
}

export type UseSshInteractionsResult = {
  request: SshInteractionRequest | null
  credentialsRequest: SshCredentialsPromptRequest | null
  keyboardInteractiveRequest: SshKeyboardInteractiveRequest | null
  hostVerificationRequest: SshHostVerificationRequest | null
  keyPassphraseRequest: SshKeyPassphrasePromptRequest | null
  errorMessage: string | null
  isResolving: boolean
  waitForSshInteractionListener(): Promise<void>
  beginConnectionTest(onAccepted?: (request: SshHostVerificationRequest) => void): string
  endConnectionTest(testId: string): Promise<boolean>
  cancelConnectionTest(testId: string): void
  resolve(requestId: string, response: SshInteractionResponse): Promise<boolean>
  cancelCredentials(): Promise<void>
  submitCredentials(input: SshCredentialsInput): Promise<void>
  cancelKeyboardInteractive(): Promise<void>
  submitKeyboardInteractive(answers: string[]): Promise<void>
  cancelKeyPassphrase(): Promise<void>
  submitKeyPassphrase(input: { passphrase: string; savePassphrase: boolean }): Promise<void>
  rejectHost(): Promise<void>
  acceptHostOnce(): Promise<void>
  acceptHostAndSave(): Promise<void>
}

type ConnectionTest = {
  onAccepted?: (request: SshHostVerificationRequest) => void
  closed: boolean
  canceled: boolean
  pending: Set<Promise<void>>
  canceledSignal: Promise<void>
  releaseCanceled(): void
}

function isStaleSshInteractionError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : String(error)
  return /SSH interaction (?:request is no longer pending|receiver is no longer available)/i.test(message)
}

export function useSshInteractions({
  desktopApi,
  isMainWorkspaceWindow = false,
  isConnectionFormWindow = false,
  onHostTrustAccepted,
  onCanceled,
  onError
}: UseSshInteractionsOptions): UseSshInteractionsResult {
  const [queue, setQueue] = useState(createSshInteractionQueue)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [resolvingRequestId, setResolvingRequestId] = useState<string | null>(null)
  const resolvingRequestIdsRef = useRef(new Set<string>())
  const sshInteractionRegistrationRef = useRef<Promise<void>>(Promise.resolve())
  const connectionTestsRef = useRef(new Map<string, ConnectionTest>())
  const connectionTestCounterRef = useRef(0)
  const onErrorRef = useRef(onError)
  onErrorRef.current = onError

  useEffect(() => {
    if (!desktopApi) {
      sshInteractionRegistrationRef.current = Promise.resolve()
      return
    }

    let active = true
    let unsubscribe: (() => void) | null = null
    const registration = desktopApi
      .onSshInteraction((nextRequest) => {
        // Connection tests are owned by the form that started them. Normal
        // SSH sessions are owned by the main workspace. Every Tauri window
        // receives the app-wide event, so filter here before a request can be
        // resolved by the wrong renderer or become invisible in a child
        // window.
        const isConnectionTest = nextRequest.tabId.startsWith('connection-test-')
        const test = connectionTestsRef.current.get(nextRequest.tabId)
        const canHandleRequest = isConnectionTest ? Boolean(test && !test.closed) : isMainWorkspaceWindow
        if (!active || !canHandleRequest) {
          return
        }

        void desktopApi.showCurrentWindow().catch(() => undefined)
        setQueue((current) => enqueueSshInteraction(current, nextRequest))
        setErrorMessage(null)
      })
      .then((stopListening) => {
        if (!active) {
          stopListening()
          return
        }
        unsubscribe = stopListening
      })
      .catch((error) => {
        if (active) {
          onErrorRef.current('注册 SSH 交互监听', error)
          setErrorMessage(error instanceof Error ? error.message : String(error))
        }
        throw error
      })
    const stopFlowEnded = isMainWorkspaceWindow
      ? desktopApi.onSshInteractionFlowEnded?.((flowId) =>
          setQueue((current) => clearSshInteractionFlow(current, flowId))
        )
      : undefined
    sshInteractionRegistrationRef.current = registration
    // A renderer can exist without an active connection test. Avoid an
    // unhandled rejection in that case while still letting a test that was
    // waiting for registration receive the original error.
    void registration.catch(() => undefined)

    return () => {
      active = false
      stopFlowEnded?.()
      void registration.then(
        () => {
          unsubscribe?.()
        },
        () => undefined
      )
    }
  }, [desktopApi, isConnectionFormWindow, isMainWorkspaceWindow])

  const waitForSshInteractionListener = useCallback(async () => {
    await sshInteractionRegistrationRef.current
  }, [])

  const beginConnectionTest = useCallback((onAccepted?: (request: SshHostVerificationRequest) => void) => {
    const nonce =
      globalThis.crypto?.randomUUID?.() ??
      `${Date.now()}-${++connectionTestCounterRef.current}-${Math.random().toString(36).slice(2)}`
    const id = `connection-test-${nonce}`
    let releaseCanceled = () => {}
    const canceledSignal = new Promise<void>((resolve) => {
      releaseCanceled = resolve
    })
    connectionTestsRef.current.set(id, {
      onAccepted,
      closed: false,
      canceled: false,
      pending: new Set(),
      canceledSignal,
      releaseCanceled
    })
    return id
  }, [])

  const endConnectionTest = useCallback(async (testId: string) => {
    const test = connectionTestsRef.current.get(testId)
    if (!test) return false
    test.closed = true
    if (test.pending.size) {
      let timer: ReturnType<typeof setTimeout> | undefined
      const timeout = new Promise<false>((resolve) => {
        timer = setTimeout(() => resolve(false), 30_000)
      })
      const finished = await Promise.race([
        Promise.all([...test.pending]).then(() => true),
        test.canceledSignal.then(() => false),
        timeout
      ])
      if (timer) clearTimeout(timer)
      if (!finished) test.canceled = true
    }
    if (connectionTestsRef.current.get(testId) === test) connectionTestsRef.current.delete(testId)
    setQueue((current) => clearSshInteractionsForTab(current, testId))
    return !test.canceled
  }, [])

  const cancelConnectionTest = useCallback((testId: string) => {
    const test = connectionTestsRef.current.get(testId)
    if (!test) return
    test.closed = true
    test.canceled = true
    test.releaseCanceled()
    connectionTestsRef.current.delete(testId)
    setQueue((current) => clearSshInteractionsForTab(current, testId))
  }, [])

  const resolve = useCallback(
    async (requestId: string, response: SshInteractionResponse) => {
      if (!desktopApi || resolvingRequestIdsRef.current.has(requestId)) {
        return false
      }

      const original = [...queue.flows.values()].flat().find((item) => item.requestId === requestId)
      const isTest = original?.tabId.startsWith('connection-test-') ?? false
      const owner = original ? connectionTestsRef.current.get(original.tabId) : undefined
      const stillOwned = () =>
        !isTest || Boolean(owner && !owner.canceled && connectionTestsRef.current.get(original!.tabId) === owner)
      if (!stillOwned()) return false
      resolvingRequestIdsRef.current.add(requestId)
      setResolvingRequestId(requestId)
      try {
        await desktopApi.resolveSshInteraction(requestId, response)
        if (!stillOwned()) return false
        setQueue((current) => removeSshInteraction(current, requestId))
        setErrorMessage(null)
        const active = getActiveSshInteraction(queue)
        const canceled = response.kind === 'host-verification' ? response.decision === 'cancel' : response.canceled
        if (canceled && active?.requestId === requestId) {
          onCanceled?.(active.tabId)
        }
        return true
      } catch (error) {
        if (!stillOwned()) return false
        onError('响应 SSH 交互', error)
        if (isStaleSshInteractionError(error)) {
          // The backend removes timed-out requests so a late click must not
          // leave an unusable MFA/host-key modal covering the workspace.
          // Keep the parent connection error for retry diagnostics, but drop
          // this stale request from the renderer queue immediately.
          setQueue((current) => removeSshInteraction(current, requestId))
          setErrorMessage(null)
        } else {
          setErrorMessage(error instanceof Error ? error.message : String(error))
        }
        return false
      } finally {
        resolvingRequestIdsRef.current.delete(requestId)
        setResolvingRequestId((current) => (current === requestId ? null : current))
      }
    },
    [desktopApi, onError, onCanceled, queue]
  )

  const request = getActiveSshInteraction(queue)
  useEffect(() => {
    const requestId = request?.requestId
    const expiresAt = request?.expiresAt
    if (!requestId || typeof expiresAt !== 'number') {
      return
    }

    const dismissExpiredRequest = () => {
      // The backend owns the actual timeout and cleanup. This renderer-side
      // guard prevents a stale dialog from covering the workspace while a
      // late IPC response is still making its way back from Tauri.
      setQueue((current) => removeSshInteraction(current, requestId))
      if (request.tabId.startsWith('connection-test-')) cancelConnectionTest(request.tabId)
      setErrorMessage(null)
      resolvingRequestIdsRef.current.delete(requestId)
      setResolvingRequestId((current) => (current === requestId ? null : current))
    }
    const delay = Math.max(0, expiresAt - Date.now())
    const timer = setTimeout(dismissExpiredRequest, delay)
    return () => clearTimeout(timer)
  }, [cancelConnectionTest, request?.expiresAt, request?.requestId, request?.tabId])

  const credentialsRequest = request?.kind === 'credentials' ? request : null
  const keyboardInteractiveRequest = request?.kind === 'keyboard-interactive' ? request : null
  const hostVerificationRequest = request?.kind === 'host-verification' ? request : null
  const keyPassphraseRequest = request?.kind === 'key-passphrase' ? request : null

  const cancelCredentials = useCallback(async () => {
    if (!credentialsRequest) {
      return
    }

    await resolve(credentialsRequest.requestId, {
      kind: 'credentials',
      canceled: true
    })
  }, [credentialsRequest, resolve])

  const submitCredentials = useCallback(
    async (input: SshCredentialsInput) => {
      if (!credentialsRequest) {
        return
      }

      const username = input.username.trim()
      if (!username && !credentialsRequest.passwordOnly) {
        setErrorMessage(t.sshAuthPromptUsernameRequired)
        return
      }
      if (input.authType === 'privateKey' ? !input.privateKeyId : !input.password) {
        setErrorMessage(input.authType === 'privateKey' ? t.privateKeyChooseImported : t.sshAuthPromptPasswordRequired)
        return
      }

      await resolve(credentialsRequest.requestId, {
        kind: 'credentials',
        canceled: false,
        ...input,
        username
      })
    },
    [credentialsRequest, resolve]
  )

  const cancelKeyPassphrase = useCallback(async () => {
    if (!keyPassphraseRequest) return
    await resolve(keyPassphraseRequest.requestId, { kind: 'key-passphrase', canceled: true })
  }, [keyPassphraseRequest, resolve])

  const submitKeyPassphrase = useCallback(
    async ({ passphrase, savePassphrase }: { passphrase: string; savePassphrase: boolean }) => {
      if (!keyPassphraseRequest) return
      if (!passphrase) {
        setErrorMessage(t.sshKeyPassphraseEmpty)
        return
      }
      await resolve(keyPassphraseRequest.requestId, {
        kind: 'key-passphrase',
        canceled: false,
        passphrase,
        savePassphrase
      })
    },
    [keyPassphraseRequest, resolve]
  )

  const resolveHostVerification = useCallback(
    async (decision: 'accept-once' | 'accept-and-save' | 'cancel') => {
      if (!hostVerificationRequest) {
        return
      }

      const test = connectionTestsRef.current.get(hostVerificationRequest.tabId)
      if (hostVerificationRequest.tabId.startsWith('connection-test-') && (!test || test.closed)) return
      let finish: (() => void) | undefined
      const pending = test
        ? new Promise<void>((done) => {
            finish = done
          })
        : undefined
      if (pending) test?.pending.add(pending)
      try {
        const accepted = await resolve(hostVerificationRequest.requestId, {
          kind: 'host-verification',
          decision
        })
        if (accepted && decision === 'accept-and-save' && !test?.canceled) {
          const onAccepted = test?.onAccepted ?? onHostTrustAccepted
          onAccepted?.(hostVerificationRequest)
        }
      } finally {
        finish?.()
        if (pending) test?.pending.delete(pending)
      }
    },
    [hostVerificationRequest, onHostTrustAccepted, resolve]
  )

  const cancelKeyboardInteractive = useCallback(async () => {
    if (keyboardInteractiveRequest)
      await resolve(keyboardInteractiveRequest.requestId, { kind: 'keyboard-interactive', canceled: true })
  }, [keyboardInteractiveRequest, resolve])

  const submitKeyboardInteractive = useCallback(
    async (answers: string[]) => {
      if (keyboardInteractiveRequest)
        await resolve(keyboardInteractiveRequest.requestId, { kind: 'keyboard-interactive', canceled: false, answers })
    },
    [keyboardInteractiveRequest, resolve]
  )

  const rejectHost = useCallback(async () => {
    await resolveHostVerification('cancel')
  }, [resolveHostVerification])

  const acceptHostOnce = useCallback(async () => {
    await resolveHostVerification('accept-once')
  }, [resolveHostVerification])

  const acceptHostAndSave = useCallback(async () => {
    await resolveHostVerification('accept-and-save')
  }, [resolveHostVerification])

  return {
    request,
    credentialsRequest,
    keyboardInteractiveRequest,
    hostVerificationRequest,
    keyPassphraseRequest,
    errorMessage,
    isResolving: Boolean(request && resolvingRequestId === request.requestId),
    waitForSshInteractionListener,
    beginConnectionTest,
    endConnectionTest,
    cancelConnectionTest,
    resolve,
    cancelCredentials,
    submitCredentials,
    cancelKeyboardInteractive,
    submitKeyboardInteractive,
    cancelKeyPassphrase,
    submitKeyPassphrase,
    rejectHost,
    acceptHostOnce,
    acceptHostAndSave
  }
}
