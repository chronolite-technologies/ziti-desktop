import assert from 'node:assert/strict'
import { test } from 'node:test'
import { controllerOfToken, filterServices, nameFromTokenFile, validIdentityName } from '../app/identities.mjs'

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

function token(claims) {
  const part = btoa(JSON.stringify(claims)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
  return `h.${part}.s`
}

test('the controller address comes from the iss claim of the token', () => {
  assert.equal(controllerOfToken(token({ iss: 'https://ctrl.example.org:1280' })), 'ctrl.example.org:1280')
  assert.equal(controllerOfToken(token({ iss: 'http://ctrl.example.org' })), null)
  assert.equal(controllerOfToken(token({ sub: 'x' })), null)
  assert.equal(controllerOfToken('not a token'), null)
})
