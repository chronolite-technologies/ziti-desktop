export const navigation = [
  { label: 'Identities', to: '/', subPages: ['/identity'] },
  { label: 'Activity', to: '/activity' },
  { label: 'Settings', to: '/settings' },
]

/**
 * Find the navigation item of a route, including its sub pages.
 * @param {string} path route path without query
 * @returns {(typeof navigation)[number] | undefined} item to mark as current
 */
export function activeNavigation(path) {
  return navigation.find(item => item.to === path || item.subPages?.includes(path))
}
