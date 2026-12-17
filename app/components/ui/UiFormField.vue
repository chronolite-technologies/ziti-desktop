<script setup lang="ts">
defineProps<{ label: string, hint?: string }>()

const id = useId()
</script>

<template>
  <div role="group" :aria-labelledby="`${id}-label`" :aria-describedby="hint ? `${id}-hint` : undefined" class="flex flex-col gap-1.5">
    <span :id="`${id}-label`" class="text-xs font-medium text-foreground">{{ label }}</span>
    <slot />
    <span v-if="hint" :id="`${id}-hint`" class="text-[0.625rem] text-muted-foreground">{{ hint }}</span>
  </div>
</template>
