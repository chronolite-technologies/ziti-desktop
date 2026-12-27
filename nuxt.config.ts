import { defineNuxtConfig } from 'nuxt/config'
import UnoCSS from 'unocss/vite'

export default defineNuxtConfig({
  compatibilityDate: '2026-11-24',
  telemetry: false,
  devtools: { enabled: false },
  ssr: false,
  css: ['@unocss/reset/tailwind.css', '~/assets/theme.css', '~/assets/main.css'],
  app: { head: { title: 'ziti-desktop', htmlAttrs: { lang: 'en' }, viewport: 'width=device-width, initial-scale=1, viewport-fit=cover' } },
  devServer: { host: '127.0.0.1', port: 1420 },
  router: { options: { hashMode: true } },
  vite: {
    plugins: [UnoCSS()],
    clearScreen: false,
    optimizeDeps: { include: ['@tauri-apps/api/core', '@tauri-apps/api/event', '@tauri-apps/api/window'] },
    server: { strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  },
})
