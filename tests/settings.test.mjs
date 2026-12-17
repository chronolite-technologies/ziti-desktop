import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyDark, resolveDark } from '../app/settings.mjs'

test('system theme follows the system, fixed themes ignore it', () => {
  assert.equal(resolveDark('system', true), true)
  assert.equal(resolveDark('system', false), false)
  assert.equal(resolveDark('light', true), false)
  assert.equal(resolveDark('dark', false), true)
})

test('theme switch pauses transitions and animations until the next frames', () => {
  const classes = new Set()
  const root = { classList: { add: (...c) => c.forEach(x => classes.add(x)), remove: (...c) => c.forEach(x => classes.delete(x)), toggle: (c, on) => on ? classes.add(c) : classes.delete(c) }, offsetHeight: 0 }
  const frames = []
  applyDark(root, true, cb => frames.push(cb))
  assert.ok(classes.has('dark') && classes.has('disable-transitions') && classes.has('disable-animations'))
  frames.shift()()
  assert.ok(classes.has('disable-transitions'), 'still paused after one frame')
  frames.shift()()
  assert.deepEqual([...classes], ['dark'])
})
