<script setup lang="ts">
type Tone = 'neutral' | 'success' | 'warning' | 'danger'

const props = withDefaults(defineProps<{ tone?: Tone, size?: 'xs' | 'sm' }>(), { tone: 'neutral', size: 'sm' })

const TONES: Record<Tone, string> = {
  neutral: 'border-border bg-muted text-muted-foreground',
  success: 'border-success/30 bg-success-subtle text-success-text',
  warning: 'border-warning/30 bg-warning-subtle text-warning-text',
  danger: 'border-danger/30 bg-danger-subtle text-danger-text',
}
const SIZES = { xs: 'px-1', sm: 'px-1.5 py-px' }
</script>

<template>
  <span class="inline-flex items-center rounded-sm border text-xs font-medium" :class="[TONES[props.tone], SIZES[props.size]]">
    <span class="txt"><slot /></span>
  </span>
</template>
