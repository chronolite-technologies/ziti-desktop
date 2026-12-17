import assert from 'node:assert/strict'
import { access } from 'node:fs/promises'
import { it } from 'node:test'
import { activeNavigation, navigation } from '../app/navigation.mjs'

it('every navigation destination has a page and an accessible label', async () => {
  assert.equal(new Set(navigation.map(item => item.to)).size, navigation.length)
  for (const item of navigation) {
    assert.ok(item.label.trim())
    const page = item.to === '/' ? 'index' : item.to.slice(1)
    await access(new URL(`../app/pages/${page}.vue`, import.meta.url))
    for (const sub of item.subPages ?? [])
      await access(new URL(`../app/pages${sub}.vue`, import.meta.url))
  }
})

it('a sub page marks the navigation item it belongs to', () => {
  assert.equal(activeNavigation('/').label, 'Identities')
  assert.equal(activeNavigation('/identity').label, 'Identities')
  assert.equal(activeNavigation('/activity').label, 'Activity')
  assert.equal(activeNavigation('/nowhere'), undefined)
})
