import assert from 'node:assert/strict'
import { test } from 'node:test'
import { filterByName, filterEntries, formatTime, levelName, levelTone, routerNames } from '../app/activity.mjs'

test('syslog levels map to names and tones', () => {
  assert.equal(levelName(3), 'error')
  assert.equal(levelName(9), 'info')
  assert.equal(levelTone(2), 'danger')
  assert.equal(levelTone(4), 'warning')
  assert.equal(levelTone(6), 'neutral')
})

test('time shows day, month and seconds', () => {
  assert.match(formatTime(new Date(2026, 11, 7, 9, 5, 3).getTime()), /^07\.12\. 09:05:03$/)
})

test('filter matches message, text and identity without case', () => {
  const entries = [{ message: 'Dial failed: no terminators' }, { text: 'services changed', identity: 'ops' }]
  assert.equal(filterEntries(entries, 'TERMINATORS').length, 1)
  assert.equal(filterEntries(entries, 'ops').length, 1)
  assert.equal(filterEntries(entries, ' ').length, 2)
})

test('router names come from the router lines of the log', () => {
  const lines = [
    { message: 'ztx[ops] added edge router er-1@tls://er.example:443' },
    { message: 'ztx[ops] router er-2 connected' },
    { message: 'ztx[ops] router: er-1, status: connected, address: tls://x' },
    { message: 'ztx[ops] router er-2 disconnected' },
    { message: 'Dial failed' },
  ]
  assert.deepEqual(routerNames(lines), ['er-1', 'er-2'])
})

test('name filter matches whole names only', () => {
  const lines = [
    { message: 'service[web] dial ok' },
    { message: 'service[web-admin] dial ok' },
    { message: 'ztx[ops] router er-1 connected' },
  ]
  assert.equal(filterByName(lines, 'web').length, 1)
  assert.equal(filterByName(lines, 'er-1').length, 1)
  assert.equal(filterByName(lines, '').length, 3)
  assert.equal(filterByName([{ message: 'a.b c' }], 'a.b').length, 1)
  assert.equal(filterByName([{ message: 'axb c' }], 'a.b').length, 0)
})
