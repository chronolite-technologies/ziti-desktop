/** Window settings. The backend stores them in the app config directory. */

/** Theme choices with their display label. */
export const THEME_OPTIONS = [
  { value: 'system', label: 'System' },
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
]

export const THEMES = THEME_OPTIONS.map(t => t.value)

export const DEFAULT_SETTINGS = Object.freeze({ theme: 'system', notifyLogin: true, notifyServices: true, refreshOnStart: false })

/** Return true when the window uses the dark theme. */
export function resolveDark(theme, systemDark) {
  return theme === 'system' ? systemDark : theme === 'dark'
}

/**
 * Switch the dark class on `root`. Transitions and animations pause until two
 * frames later, so every element changes colour at once (classes
 * `disable-transitions` and `disable-animations`, defined in main.css).
 */
export function applyDark(root, dark, nextFrame) {
  root.classList.add('disable-transitions', 'disable-animations')
  root.classList.toggle('dark', dark)
  void root.offsetHeight
  nextFrame(() => nextFrame(() => root.classList.remove('disable-transitions', 'disable-animations')))
}
