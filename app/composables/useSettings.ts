import type { Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ref, watch } from 'vue'
import { applyDark, DEFAULT_SETTINGS, resolveDark } from '../settings.mjs'
import { useSystemDark } from './useSystemDark'

interface Settings { theme: string, notifyLogin: boolean, notifyServices: boolean, refreshOnStart: boolean }

let settings: Ref<Settings> | undefined

/**
 * Shared app settings: theme, notice switches and the login refresh at start. The backend loads and
 * saves them; a change is saved only after the first load, so the defaults
 * never overwrite the saved file.
 */
export function useSettings(): Ref<Settings> {
  if (settings)
    return settings
  const s = ref<Settings>({ ...DEFAULT_SETTINGS })
  const systemDark = useSystemDark()
  watch([() => s.value.theme, systemDark], ([theme, dark]) => {
    applyDark(document.documentElement, resolveDark(theme, dark), requestAnimationFrame)
  }, { immediate: true })
  invoke<Settings>('load_settings')
    .then((saved) => { s.value = saved })
    .catch(e => console.error('settings not loaded, using defaults:', e))
    .finally(() => {
      watch(s, v => invoke('save_settings', { settings: v })
        .catch(e => console.error('settings not saved:', e)), { deep: true })
    })
  settings = s
  return s
}
