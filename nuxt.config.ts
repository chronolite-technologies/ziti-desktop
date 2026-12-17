import { defineNuxtConfig } from 'nuxt/config'
import base from './nuxt.base'

export default defineNuxtConfig({ ...base, ssr: false, devServer: { host: '127.0.0.1', port: 1420 }, router: { options: { hashMode: true } }, vite: { ...base.vite, clearScreen: false, optimizeDeps: { include: ['@tauri-apps/api/core', '@tauri-apps/api/event', '@tauri-apps/api/window'] }, server: { strictPort: true, watch: { ignored: ['**/src-tauri/**'] } } } })
