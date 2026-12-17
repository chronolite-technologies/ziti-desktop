import assert from 'node:assert/strict'
import { test } from 'node:test'
import { filterServices, nameFromTokenFile, validIdentityName } from '../app/identities.mjs'

test('name from token file drops the extension and unsafe characters', () => {
  assert.equal(nameFromTokenFile('ops alice.jwt'), 'ops-alice')
  assert.equal(nameFromTokenFile('../.laptop.JWT'), 'laptop')
})

test('identity name follows the backend rule', () => {
  assert.ok(validIdentityName('laptop-2_x.y'))
  for (const bad of ['', '.hidden', 'a/b', 'a b', 'x'.repeat(65), 'ä'])
    assert.ok(!validIdentityName(bad), bad)
})

test('service filter matches name, address or port, ignoring case', () => {
  const services = [
    { name: 'argocd', addresses: [{ text: 'argocd.int.example' }], ports: ['443'] },
    { name: 'trainer-ssh', addresses: [{ text: 'trainer.int.example' }], ports: ['22'] },
  ]
  assert.deepEqual(filterServices(services, '').map(s => s.name), ['argocd', 'trainer-ssh'])
  assert.deepEqual(filterServices(services, ' ArgoCD ').map(s => s.name), ['argocd'])
  assert.deepEqual(filterServices(services, 'trainer.int').map(s => s.name), ['trainer-ssh'])
  assert.deepEqual(filterServices(services, '22').map(s => s.name), ['trainer-ssh'])
  assert.deepEqual(filterServices(services, 'nothing'), [])
})
