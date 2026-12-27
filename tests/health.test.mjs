import assert from 'node:assert/strict'
import { test } from 'node:test'
import { authText, describeHealth, describeOverlap, fileName, groupKey, healthBadge, identitiesNeedingAttention, loginAction, loginEndText, mfaCodeFailure, mfaDueText, mfaStep, overlapKey, rememberProviders, serviceSummary, shortTime } from '../app/health.mjs'

test('expired login is a danger warning', () => {
  assert.deepEqual(describeHealth('ext_login_expired'), { label: 'Login expired', tone: 'danger', warn: true })
})

test('unknown state is a warning, not silent', () => {
  assert.equal(describeHealth('something_new').warn, true)
})

test('only warning states need attention', () => {
  const ids = [{ name: 'a', health: 'ok' }, { name: 'b', health: 'no_services' }, { name: 'c', health: 'disabled' }]
  assert.deepEqual(identitiesNeedingAttention(ids).map(i => i.name), ['b'])
})

test('file name of unix and windows identity paths', () => {
  assert.equal(fileName('/opt/openziti/etc/identities/ops.json'), 'ops.json')
  assert.equal(fileName('C:\\ziti\\ops.json'), 'ops.json')
})

const pair = { patternIdentity: 'laptop', patternIdentifier: '/ids/laptop.json', coveredIdentity: 'ops', coveredIdentifier: '/ids/ops.json' }
const choice = 'The Tunnel ranks both entries the same, so which identity carries the traffic is not fixed. Switch one of the two identities off if a service does not answer.'

test('overlap of two wildcards names both identities and the consequence', () => {
  const text = describeOverlap({ ...pair, pattern: '*.example', coveredNames: ['*.a.example', '*.b.example'] })
  assert.equal(text.title, 'laptop and ops both catch 2 address ranges')
  assert.equal(text.body, `laptop (laptop.json) catches every address under *.example. ops (ops.json) catches the ranges listed below, which lie inside it. ${choice}`)
})

test('overlap of equal exact names reads as both identities providing them', () => {
  const text = describeOverlap({ ...pair, pattern: '', coveredNames: ['git.example'] })
  assert.equal(text.title, 'laptop and ops both provide 1 address')
  assert.equal(text.body, `laptop (laptop.json) and ops (ops.json) both list the address below. ${choice}`)
})

test('healthy identity shows no badge, others show their label', () => {
  assert.deepEqual(healthBadge('ok'), { label: 'Connected', tone: 'success' })
  assert.deepEqual(healthBadge('ext_login_expired'), { label: 'Login expired', tone: 'danger' })
})

test('service summary counts services and names inaccessible ones', () => {
  assert.equal(serviceSummary([{ accessible: true }]), '1 service')
  assert.equal(serviceSummary([{ accessible: true }, { accessible: false }, {}]), '3 services, 1 not accessible')
})

test('overlap key differs per pattern and covered identity', () => {
  const o = { patternIdentifier: 'a', pattern: '*.x', coveredIdentifier: 'b' }
  assert.notEqual(overlapKey(o), overlapKey({ ...o, pattern: '' }))
})

test('login state text names what a partial login waits for', () => {
  assert.equal(authText({ state: 'authenticated', needs: null }), 'Logged in')
  assert.equal(authText({ state: 'partial', needs: 'ext_jwt' }), 'Waiting for external login')
  assert.equal(authText({ state: 'partial', needs: 'totp_code' }), 'Waiting for MFA code')
  assert.equal(authText({ state: 'failed', needs: null }), 'Login failed')
})

test('no login state from an older daemon gives no text', () => {
  assert.equal(authText(null), null)
  assert.equal(authText(undefined), null)
})

test('unknown login state is shown as is', () => {
  assert.equal(authText({ state: 'something_new', needs: null }), 'Login: something_new')
})

test('remembered sso identities keep the last provider, or null for a secondary login', () => {
  const known = rememberProviders({ '/a': 'old' }, [
    { identifier: '/a', health: 'ok', extAuthProviders: ['idp'], loginEndExact: false },
    { identifier: '/b', health: 'ext_login_expired', extAuthProviders: [], loginEndExact: false },
    { identifier: '/c', health: 'ok', extAuthProviders: [], loginEndExact: true },
    { identifier: '/d', health: 'ok', extAuthProviders: [], loginEndExact: false },
  ])
  assert.deepEqual(known, { '/a': 'idp', '/b': null, '/c': null })
  assert.deepEqual(rememberProviders(known, [{ identifier: '/a', health: 'ok', extAuthProviders: [], loginEndExact: true }]), known)
})

test('login action: expired login asks for a new login, with or without a provider', () => {
  const i = { identifier: '/a', active: true, health: 'ext_login_expired', extAuthProviders: ['idp'] }
  assert.deepEqual(loginAction(i, {}), { provider: 'idp', label: 'Login again' })
  assert.deepEqual(loginAction({ ...i, extAuthProviders: [] }, {}), { provider: null, label: 'Login again' })
})

test('login action: active sso identity offers a refresh with the remembered provider', () => {
  const i = { identifier: '/a', active: true, health: 'ok', extAuthProviders: [], auth: { state: 'authenticated' }, loginEndExact: true }
  assert.deepEqual(loginAction(i, { '/a': 'idp' }), { provider: 'idp', label: 'Refresh login' })
  assert.deepEqual(loginAction(i, { '/a': null }), { provider: null, label: 'Refresh login' })
})

test('login action: no refresh when the daemon reports no running login', () => {
  const i = { identifier: '/a', active: true, health: 'ok', extAuthProviders: [], auth: { state: 'authenticated' }, loginEndExact: true }
  assert.equal(loginAction({ ...i, auth: null }, { '/a': 'idp' }), null)
  assert.equal(loginAction({ ...i, loginEndExact: false }, { '/a': 'idp' }), null)
})

test('login action: none for an identity without sso or switched off', () => {
  assert.equal(loginAction({ identifier: '/a', active: true, health: 'ok', extAuthProviders: [] }, {}), null)
  assert.equal(loginAction({ identifier: '/a', active: false, health: 'disabled', extAuthProviders: [] }, { '/a': 'idp' }), null)
})

test('login end text: exact, estimate and none', () => {
  const at = Date.UTC(2026, 11, 8, 15, 30) / 1000
  const fmt = ms => new Date(ms).toISOString()
  assert.equal(loginEndText({ loginEndsAt: at, loginEndExact: true }, fmt), 'Login valid until 2026-12-08T15:30:00.000Z')
  assert.equal(loginEndText({ loginEndsAt: at, loginEndExact: false }, fmt), 'Login valid until about 2026-12-08T15:30:00.000Z')
  assert.equal(loginEndText({ loginEndsAt: null, loginEndExact: false }, fmt), null)
})

const noMfa = { active: true, auth: null, mfa: { enabled: false, needed: false, postureRequired: false, postureFailing: false, codeDueIn: null } }
const withMfa = mfa => ({ ...noMfa, mfa: { ...noMfa.mfa, ...mfa } })

test('mfa step asks for an enrollment the daemon waits for', () => {
  assert.equal(mfaStep({ ...noMfa, auth: { state: 'partial', needs: 'totp_enroll' } }), 'enroll')
  // fork/rpm daemons report no AuthNeeds: a prompt without MFA is an enrollment
  assert.equal(mfaStep(withMfa({ needed: true })), 'enroll')
})

test('mfa step asks for a code the daemon waits for', () => {
  assert.equal(mfaStep({ ...noMfa, auth: { state: 'partial', needs: 'totp_code' } }), 'code')
  assert.equal(mfaStep(withMfa({ enabled: true, needed: true })), 'code')
})

test('mfa step asks for a code when an MFA posture check fails', () => {
  assert.equal(mfaStep(withMfa({ enabled: true, postureRequired: true, postureFailing: true })), 'code')
})

test('mfa step offers an enrollment to every active identity without MFA', () => {
  assert.equal(mfaStep(withMfa({ postureRequired: true })), 'offer')
  assert.equal(mfaStep(noMfa), 'offer')
  assert.equal(mfaStep({ ...noMfa, active: false }), null)
  assert.equal(mfaStep({ ...withMfa({ postureRequired: true, needed: true }), active: false }), null)
})

test('mfa step offers a new code shortly before a posture timeout', () => {
  assert.equal(mfaStep(withMfa({ enabled: true, codeDueIn: 120 })), 'renew')
  assert.equal(mfaStep(withMfa({ enabled: true, codeDueIn: 3000 })), null)
})

test('mfa due text shows whole minutes, rounded up, and a run out code', () => {
  assert.equal(mfaDueText(withMfa({ enabled: true, codeDueIn: 1500 }).mfa), 'MFA code due in 25 min')
  assert.equal(mfaDueText(withMfa({ enabled: true, codeDueIn: 30 }).mfa), 'MFA code due in 1 min')
  assert.equal(mfaDueText(withMfa({ enabled: true, codeDueIn: 0 }).mfa), 'MFA code needed')
  assert.equal(mfaDueText(withMfa({ enabled: true }).mfa), null)
  assert.equal(mfaDueText(withMfa({ codeDueIn: 0 }).mfa), null)
})

test('group key splits a TOTP key into blocks of four', () => {
  assert.equal(groupKey('ABCDEFGHIJ'), 'ABCD EFGH IJ')
  assert.equal(groupKey(''), '')
})

test('a refused MFA code shows the code hint, other errors their text', () => {
  assert.equal(mfaCodeFailure('tunnel rejected the command: invalid code'), null)
  assert.equal(mfaCodeFailure('code must be 6 to 16 letters or digits'), null)
  assert.equal(mfaCodeFailure('tunnel socket not reachable: No such file'), 'tunnel socket not reachable: No such file')
})

test('short time shows only the time for today and the date otherwise', () => {
  const now = new Date(2026, 11, 27, 18, 0).getTime()
  const today = shortTime(new Date(2026, 11, 27, 9, 5).getTime(), now)
  const earlier = shortTime(new Date(2026, 11, 20, 9, 5).getTime(), now)
  assert.doesNotMatch(today, /20|27/)
  assert.notEqual(earlier, today)
  assert.match(earlier, /20/)
})
