<script setup lang="ts">
const props = withDefaults(defineProps<{ size?: 'sm' | 'md', error?: boolean }>(), { size: 'md', error: false })
const model = defineModel<string>({ default: '' })

const SIZES = { sm: 'h-[var(--prm-control-sm)]', md: 'h-[var(--prm-control-md)]' }
</script>

<template>
  <input
    v-model="model"
    class="min-w-0 rounded-md border bg-background px-3 text-sm text-foreground placeholder:text-muted-foreground disabled:cursor-not-allowed"
    :class="[SIZES[props.size], props.error ? 'border-danger' : 'border-input']"
    :aria-invalid="props.error || undefined"
  >
</template>
