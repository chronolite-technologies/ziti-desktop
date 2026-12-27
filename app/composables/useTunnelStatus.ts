import type { UnlistenFn } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { loginAction, mfaCodeFailure, rememberProviders } from '../health.mjs'

export interface AddressView { text: string, link: string | null }
export interface ServiceView {
  name: string
  protocols: string[]
  addresses: AddressView[]
  ports: string[]
  accessible: boolean | null
}
export interface IdentityView {
  name: string
  identifier: string
  active: boolean
  health: string
  services: ServiceView[]
  extAuthProviders: string[]
  auth: { state: string, needs: string | null } | null
  loginEndsAt: number | null
  loginEndExact: boolean
  mfa: MfaView
}
export interface MfaView {
  enabled: boolean
  needed: boolean
  /** A service of the identity has an MFA posture check. */
  postureRequired: boolean
  /** An MFA posture check of a service fails. */
  postureFailing: boolean
  /** Seconds until the first service needs a new code; null without an MFA posture timeout. */
  codeDueIn: number | null
}
/** TOTP enrollment data; carries the seed, so it lives only in the open dialog. */
export interface EnrollmentView {
  qrSvg: string
  secret: string
  recoveryCodes: string[]
}
export interface Overlap {
  pattern: string
  patternIdentity: string
  patternIdentifier: string
  coveredIdentity: string
  coveredIdentifier: string
  coveredNames: string[]
}
export interface DaemonInfo {
  version: string
  minimum: string
  supported: boolean
}
export interface StatusView {
  daemon: DaemonInfo
  identities: IdentityView[]
  overlaps: Overlap[]
  overlapCheckIncomplete: string[]
}

/** Status poll interval; daemon events trigger extra refreshes in between. */
const POLL_MS = 15_000

// One state for all pages, so a page change keeps the last status and the
// pause state, and only one poll timer and one set of listeners run.
const status = ref<StatusView | null>(null)
const error = ref<string | null>(null)
const paused = ref(false)
const pauseBusy = ref(false)
/** Identifiers whose login start runs; each login keeps its own entry. */
const loginBusy = ref(new Set<string>())
const actionError = ref<string | null>(null)
// Last external login provider per identity; kept across app starts because
// the daemon clears the provider list once a login succeeds.
const PROVIDERS_KEY = 'ziti-desktop.login-providers'
const knownProviders = ref<Record<string, string | null>>(readProviders())

function readProviders(): Record<string, string | null> {
  try {
    return JSON.parse(localStorage.getItem(PROVIDERS_KEY) ?? '{}')
  }
  catch {
    return {}
  }
}
/** Extra reads after a login: the daemon loads the services a moment later. */
const FOLLOW_UP_MS = [500, 1_500, 3_000, 6_000]

/** Read the status again at each `FOLLOW_UP_MS` step. */
function followUp() {
  for (const ms of FOLLOW_UP_MS)
    setTimeout(() => void refresh(), ms)
}

let users = 0
let timer: ReturnType<typeof setInterval> | undefined
let unlisteners: Promise<UnlistenFn[]> | undefined

// Counts status requests; only the reply of the newest one is shown.
let statusRequest = 0

async function refresh() {
  const mine = ++statusRequest
  try {
    const reply = await invoke<StatusView>('tunnel_status')
    if (mine !== statusRequest)
      return
    status.value = reply
    error.value = null
    const next = rememberProviders(knownProviders.value, status.value.identities)
    if (JSON.stringify(next) !== JSON.stringify(knownProviders.value)) {
      knownProviders.value = next
      localStorage.setItem(PROVIDERS_KEY, JSON.stringify(next))
    }
  }
  catch (e) {
    if (mine === statusRequest)
      error.value = String(e)
  }
}

/** Run one daemon command; a refusal lands in `actionError`. Resolves to true on success. */
async function run(command: string, args?: Record<string, unknown>) {
  actionError.value = null
  try {
    await invoke(command, args)
    return true
  }
  catch (e) {
    actionError.value = String(e)
    return false
  }
}

/** Return the external login button of an identity: expired login or refresh of an active one. */
function loginButton(identity: IdentityView) {
  return loginAction(identity, knownProviders.value) as { provider: string | null, label: string } | null
}

async function login(identity: IdentityView) {
  const action = loginButton(identity)
  if (!action || loginBusy.value.has(identity.identifier))
    return
  loginBusy.value.add(identity.identifier)
  try {
    if (await run('external_login', { identifier: identity.identifier, provider: action.provider })) {
      await refresh()
      followUp()
    }
  }
  finally {
    loginBusy.value.delete(identity.identifier)
  }
}

/** Start the TOTP enrollment of an identity; null when the daemon refused it. */
async function mfaEnroll(identity: IdentityView) {
  actionError.value = null
  try {
    return await invoke<EnrollmentView>('mfa_enroll', { identifier: identity.identifier })
  }
  catch (e) {
    actionError.value = String(e)
    return null
  }
}

/**
 * Confirm the enrollment (`verify`) or send a code for a login or posture
 * check. `message` is null when the code itself was refused.
 */
async function mfaCode(identity: IdentityView, code: string, verify: boolean): Promise<{ ok: boolean, message: string | null }> {
  try {
    await invoke('mfa_code', { identifier: identity.identifier, code, verify })
  }
  catch (e) {
    return { ok: false, message: mfaCodeFailure(e) }
  }
  await refresh()
  followUp()
  return { ok: true, message: null }
}

async function togglePause() {
  pauseBusy.value = true
  try {
    await run(paused.value ? 'reconnect_all' : 'disconnect_all')
    await refresh()
  }
  finally {
    pauseBusy.value = false
  }
}

async function setEnabled(identity: IdentityView, on: boolean) {
  await run('set_identity_enabled', { identifier: identity.identifier, on })
  await refresh()
}

/** Remove an identity; resolves to false when the daemon refused. */
function remove(identity: IdentityView) {
  return run('remove_identity', { identifier: identity.identifier })
}

function start() {
  void refresh()
  invoke<boolean>('pause_state').then(p => paused.value = p).catch(() => {})
  timer = setInterval(refresh, POLL_MS)
  // The backend emits these events for each daemon event and pause change.
  unlisteners = Promise.all([
    listen('tunnel-event', refresh),
    listen<boolean>('pause-changed', (e) => {
      paused.value = e.payload
      void refresh()
    }),
  ])
}

function stop() {
  clearInterval(timer)
  void unlisteners?.then(list => list.forEach(u => u()))
}

/**
 * Shared tunnel status: read when the first page mounts, every 15 s and
 * after each daemon event; stops when the last page unmounts. Also the
 * external login, the identity commands and the pause state.
 */
export function useTunnelStatus() {
  onMounted(() => {
    if (users++ === 0)
      start()
  })
  onBeforeUnmount(() => {
    if (--users === 0)
      stop()
  })
  return { status, error, paused, pauseBusy, loginBusy, actionError, refresh, login, loginButton, mfaEnroll, mfaCode, togglePause, setEnabled, remove }
}
