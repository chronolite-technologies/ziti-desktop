<script setup lang="ts">
const props = defineProps<{ target: string }>()

// The router uses hash mode, so a plain `#id` href would navigate instead of scrolling.
function skip() {
  const element = document.getElementById(props.target)
  if (!element)
    return
  if (!element.hasAttribute('tabindex'))
    element.setAttribute('tabindex', '-1')
  element.focus()
  element.scrollIntoView()
}
</script>

<template>
  <a
    :href="`#${target}`"
    class="fixed left-2 top-2 z-50 -translate-y-[200%] rounded-md bg-primary px-4 py-2 text-sm font-medium text-primary-foreground focus:translate-y-0"
    @click.prevent="skip"
  >
    Skip to main content
  </a>
</template>
