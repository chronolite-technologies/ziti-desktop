import { defineNuxtConfig } from 'nuxt/config'
import UnoCSS from 'unocss/vite'

export default defineNuxtConfig({
  compatibilityDate: '2026-11-24',
  telemetry: false,
  devtools: { enabled: false },
  css: ['@unocss/reset/tailwind.css', '~/assets/theme.css', '~/assets/main.css'],
  app: { head: { title: 'ziti-desktop', htmlAttrs: { lang: 'en' }, viewport: 'width=device-width, initial-scale=1, viewport-fit=cover' } },
  vite: { plugins: [UnoCSS()] },
})
