/** Display text and badge tone for each identity health state of the Rust view model. */
const HEALTH = {
  ok: { label: 'Connected', tone: 'success', warn: false },
  disabled: { label: 'Off', tone: 'neutral', warn: false },
  ext_login_expired: { label: 'Login expired', tone: 'danger', warn: true },
  mfa_needed: { label: 'MFA code needed', tone: 'warning', warn: true },
  no_services: { label: 'No services', tone: 'warning', warn: true },
}

/** Return label, tone and warning flag for a health state; unknown states count as warnings. */
export function describeHealth(health) {
  return HEALTH[health] ?? { label: `Unknown (${health})`, tone: 'warning', warn: true }
}

/** Return the identities that need the attention of the user. */
export function identitiesNeedingAttention(identities) {
  return identities.filter(i => describeHealth(i.health).warn)
}

/**
 * Return the identifier-to-provider map of the identities with an external login.
 * The value is the first listed provider, or null when the daemon lists none (secondary login:
 * the daemon uses the signer the controller asked for). The daemon clears the provider list
 * after a login, so a known provider stays in the map.
 */
export function rememberProviders(known, identities) {
  const next = { ...known }
  for (const i of identities) {
    if (i.extAuthProviders.length)
      next[i.identifier] = i.extAuthProviders[0]
    else if ((i.health === 'ext_login_expired' || i.loginEndExact) && !(i.identifier in next))
      next[i.identifier] = null
  }
  return next
}

/**
 * Return provider (null: the daemon picks the signer) and button label for an external login
 * of an identity, or null. An expired login needs a new login; an active identity with a known
 * external login can refresh it.
 */
export function loginAction(identity, known) {
  const provider = identity.extAuthProviders[0] ?? known[identity.identifier] ?? null
  if (identity.health === 'ext_login_expired')
    return { provider, label: 'Login again' }
  // A refresh needs a running login that the daemon reports: `AuthState`
  // (daemons after 1.22.1) and a refresh token expiry from the diagnostics.
  if (identity.active && identity.identifier in known && identity.auth?.state === 'authenticated' && identity.loginEndExact)
    return { provider, label: 'Refresh login' }
  return null
}

/** Return the login end text of an identity, or null without a login end. `format` turns epoch ms into text. */
export function loginEndText(identity, format) {
  if (identity.loginEndsAt == null)
    return null
  const when = format(identity.loginEndsAt * 1000)
  return identity.loginEndExact ? `Login valid until ${when}` : `Login valid until about ${when}`
}

/** Return the file name of an identity path with `/` or `\` separators. */
export function fileName(identifier) {
  return identifier.split(/[\\/]/).pop()
}

/**
 * Return title and plain-language text for an intercept overlap of two
 * identities. An empty `pattern` means both identities list the same exact
 * names; otherwise a wildcard covers wildcards of the other identity.
 */
export function describeOverlap(o) {
  const n = o.coveredNames.length
  const a = `${o.patternIdentity} (${fileName(o.patternIdentifier)})`
  const b = `${o.coveredIdentity} (${fileName(o.coveredIdentifier)})`
  const choice = 'The Tunnel ranks both entries the same, so which identity carries the traffic is not fixed. Switch one of the two identities off if a service does not answer.'
  if (!o.pattern) {
    return {
      title: `${o.patternIdentity} and ${o.coveredIdentity} both provide ${n === 1 ? '1 address' : `${n} addresses`}`,
      body: `${a} and ${b} both list the ${n === 1 ? 'address' : 'addresses'} below. ${choice}`,
    }
  }
  return {
    title: `${o.patternIdentity} and ${o.coveredIdentity} both catch ${n === 1 ? '1 address range' : `${n} address ranges`}`,
    body: `${a} catches every address under ${o.pattern}. ${b} catches the ${n === 1 ? 'range' : 'ranges'} listed below, which lie inside it. ${choice}`,
  }
}

/** Return label and tone of the health badge of an identity. */
export function healthBadge(health) {
  const { label, tone } = describeHealth(health)
  return { label, tone }
}

const AUTH_STATES = {
  authenticated: 'Logged in',
  disabled: 'Login disabled',
  failed: 'Login failed',
}
const AUTH_NEEDS = {
  ext_jwt: 'Waiting for external login',
  key_pin: 'Waiting for key PIN',
  totp_code: 'Waiting for MFA code',
  totp_enroll: 'Waiting for MFA enrollment',
}

/** Return the login state text of an identity, or null when the daemon does not report it. */
export function authText(auth) {
  if (!auth)
    return null
  if (auth.state === 'partial')
    return AUTH_NEEDS[auth.needs] ?? 'Login incomplete'
  return AUTH_STATES[auth.state] ?? `Login: ${auth.state}`
}

/** Return the service count of an identity, plus the number of services it cannot reach. */
export function serviceSummary(services) {
  const count = `${services.length} ${services.length === 1 ? 'service' : 'services'}`
  const blocked = services.filter(s => s.accessible === false).length
  return blocked ? `${count}, ${blocked} not accessible` : count
}

/** Return a stable key for an intercept overlap. */
export function overlapKey(o) {
  return `${o.patternIdentifier}|${o.pattern}|${o.coveredIdentifier}`
}

/** Offer a new MFA code from this many seconds before a posture timeout runs out. */
const MFA_RENEW_SECONDS = 300

/**
 * Return the MFA step the window offers for an identity:
 * - `enroll` when the daemon waits for an enrollment. Daemons without
 *   `AuthNeeds` (fork/rpm) report it as `MfaNeeded` on an identity without MFA.
 * - `code` when the daemon waits for a code or an MFA posture check fails.
 * - `renew` shortly before a posture timeout runs out.
 * - `offer` for an active identity without MFA. A posture check is not
 *   needed: the controller accepts a TOTP enrollment at any time.
 */
export function mfaStep(identity) {
  if (!identity.active)
    return null
  const { mfa } = identity
  const needs = identity.auth?.state === 'partial' ? identity.auth.needs : null
  if (needs === 'totp_enroll' || (mfa.needed && !mfa.enabled && needs !== 'totp_code'))
    return 'enroll'
  if (needs === 'totp_code' || mfa.needed || (mfa.enabled && mfa.postureFailing))
    return 'code'
  if (!mfa.enabled)
    return 'offer'
  return mfa.codeDueIn != null && mfa.codeDueIn <= MFA_RENEW_SECONDS ? 'renew' : null
}

/** Return the time until the next MFA code, or null without an MFA timeout. */
export function mfaDueText(mfa) {
  if (!mfa.enabled || mfa.codeDueIn == null)
    return null
  if (mfa.codeDueIn === 0)
    return 'MFA code needed'
  return `MFA code due in ${Math.ceil(mfa.codeDueIn / 60)} min`
}

/** Split a TOTP key into groups of four characters for typing it by hand. */
export function groupKey(secret) {
  return secret.match(/.{1,4}/g)?.join(' ') ?? ''
}

/**
 * Return the message for a failed MFA code: null when the daemon or the
 * format check refused the code itself, else the error text, because then the
 * code was never checked (daemon down, socket not trusted).
 */
export function mfaCodeFailure(error) {
  const text = String(error)
  if (text.startsWith('tunnel rejected the command') || text.startsWith('code must be'))
    return null
  return text
}

/** Format a time in ms: time only for today, short date and time otherwise. */
export function shortTime(ms, now = Date.now()) {
  const d = new Date(ms)
  return d.toDateString() === new Date(now).toDateString()
    ? d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    : d.toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })
}
