<script setup lang="ts">
type Tone = 'info' | 'warning' | 'danger'

const props = withDefaults(defineProps<{
  tone?: Tone
  title?: string
  /** Single line, smaller text, for transient errors. */
  compact?: boolean
}>(), { tone: 'info', title: undefined, compact: false })

const TONES: Record<Tone, string> = {
  info: 'border-info/30 bg-info/10 text-info-text',
  warning: 'border-warning/30 bg-warning/10 text-warning-text',
  danger: 'border-danger/30 bg-danger/10 text-danger-text',
}
</script>

<template>
  <div
    role="alert"
    class="rounded-md border px-4"
    :class="[TONES[props.tone], props.compact ? 'flex items-center py-2 text-sm [overflow-wrap:anywhere]' : 'py-3']"
  >
    <h2 v-if="props.title" class="mb-1 font-medium leading-none tracking-tight">
      {{ props.title }}
    </h2>
    <div :class="{ 'text-sm leading-relaxed': props.title }">
      <slot />
    </div>
  </div>
</template>
