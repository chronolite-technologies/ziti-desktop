/**
 * Suggest an identity name from the token file name: drop the extension and
 * replace characters outside letters, digits, `.`, `_` and `-`.
 * @param {string} file
 * @returns {string} name for the daemon, at most 64 characters
 */
export function nameFromTokenFile(file) {
  const base = file.replace(/\.(jwt|txt)$/i, '')
  return base.replace(/[^\w.-]+/g, '-').replace(/^[.-]+/, '').slice(0, 64)
}

/**
 * Check a name the same way the app backend does.
 * @param {string} name
 * @returns {boolean} true for 1 to 64 letters, digits, `.`, `_` or `-`, not starting with `.`
 */
export function validIdentityName(name) {
  return /^[\w-][\w.-]{0,63}$/.test(name)
}

/**
 * Keep the services whose name, address or port contains the query.
 * @param {{ name: string, addresses: { text: string }[], ports: string[] }[]} services services of one identity
 * @param {string} query search text; blank keeps all
 * @returns {typeof services} matching services in their order
 */
export function filterServices(services, query) {
  const q = query.trim().toLowerCase()
  if (!q)
    return services
  return services.filter(s => [s.name, ...s.addresses.map(a => a.text), ...s.ports]
    .some(text => text.toLowerCase().includes(q)))
}
