<script setup lang="ts">
type IconName = 'check' | 'chevron-down' | 'chevron-left' | 'chevron-right' | 'inbox' | 'loader' | 'maximize' | 'minus' | 'search' | 'x'

defineProps<{ name: IconName }>()

/** Lucide icons, 24px grid, stroke only. */
const PATHS: Record<IconName, string[]> = {
  'check': ['M20 6 9 17l-5-5'],
  'chevron-down': ['m6 9 6 6 6-6'],
  'chevron-left': ['m15 18-6-6 6-6'],
  'chevron-right': ['m9 18 6-6-6-6'],
  'inbox': ['M22 12h-6l-2 3h-4l-2-3H2', 'M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z'],
  'loader': ['M21 12a9 9 0 1 1-6.219-8.56'],
  'maximize': ['M8 3H5a2 2 0 0 0-2 2v3', 'M21 8V5a2 2 0 0 0-2-2h-3', 'M3 16v3a2 2 0 0 0 2 2h3', 'M16 21h3a2 2 0 0 0 2-2v-3'],
  'minus': ['M5 12h14'],
  'search': ['m21 21-4.34-4.34', 'M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0'],
  'x': ['M18 6 6 18', 'm6 6 12 12'],
}
</script>

<template>
  <svg
    class="shrink-0"
    width="1em"
    height="1em"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    focusable="false"
  >
    <path v-for="d in PATHS[name]" :key="d" :d="d" />
  </svg>
</template>
