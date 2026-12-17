<script setup lang="ts">
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useRoute } from '#imports'
import logo from './assets/ziti-logo.svg'
import { useSettings } from './composables/useSettings'
import { activeNavigation, navigation } from './navigation.mjs'

useSettings()
const appWindow = getCurrentWindow()
const route = useRoute()
</script>

<template>
  <UiShell>
    <UiSkipLink target="main" />
    <header class="titlebar" data-tauri-drag-region>
      <span class="titlebar__name" data-tauri-drag-region><img :src="logo" alt="" class="titlebar__logo" data-tauri-drag-region><span class="txt" data-tauri-drag-region>Ziti Desktop</span></span>
      <nav aria-label="Main navigation" data-tauri-drag-region>
        <NuxtLink v-for="item in navigation" :key="item.to" :to="item.to" :data-label="item.label" :class="{ 'nav-current': activeNavigation(route.path) === item }">
          <span class="txt">{{ item.label }}</span>
        </NuxtLink>
      </nav>
      <div class="titlebar__controls">
        <button type="button" aria-label="Minimize" title="Minimize" @click="appWindow.minimize()">
          <UiIcon name="minus" />
        </button>
        <button type="button" aria-label="Maximize" title="Maximize" @click="appWindow.toggleMaximize()">
          <UiIcon name="maximize" />
        </button>
        <button type="button" class="titlebar__close" aria-label="Close" title="Close" @click="appWindow.close()">
          <UiIcon name="x" />
        </button>
      </div>
    </header>
    <main id="main" tabindex="-1" class="scroll">
      <div class="page">
        <NuxtPage />
      </div>
    </main>
  </UiShell>
</template>
