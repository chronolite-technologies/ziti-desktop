import type { Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ref } from 'vue'

let systemDark: Ref<boolean> | undefined

/**
 * Shared system dark-mode flag. WebKitGTK ignores the GNOME setting, so the
 * backend reads the desktop portal; once the portal answers, it takes
 * precedence over `prefers-color-scheme`.
 */
export function useSystemDark(): Ref<boolean> {
  if (systemDark)
    return systemDark
  const media = matchMedia('(prefers-color-scheme: dark)')
  const dark = ref(media.matches)
  let portal = false
  const fromPortal = (value: boolean | null) => {
    if (value === null)
      return
    portal = true
    dark.value = value
  }
  media.addEventListener('change', () => {
    if (!portal)
      dark.value = media.matches
  })
  invoke<boolean | null>('system_dark').then(fromPortal).catch(() => {})
  listen<boolean>('system-dark', e => fromPortal(e.payload)).catch(() => {})
  systemDark = dark
  return dark
}
