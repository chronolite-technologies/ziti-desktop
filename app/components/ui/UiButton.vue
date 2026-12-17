<script setup lang="ts">
type Variant = 'primary' | 'soft' | 'ghost' | 'danger'

const props = withDefaults(defineProps<{
  variant?: Variant
  size?: 'sm' | 'md'
  type?: 'button' | 'submit'
  disabled?: boolean
  /** Shows a spinner and blocks clicks. */
  loading?: boolean
}>(), {
  variant: 'primary',
  size: 'md',
  type: 'button',
  disabled: false,
  loading: false,
})

const VARIANTS: Record<Variant, string> = {
  primary: 'bg-primary text-primary-foreground shadow-sm hover:bg-primary/90',
  soft: 'bg-primary/10 text-primary hover:bg-primary/20',
  ghost: 'text-foreground hover:bg-muted',
  danger: 'bg-danger text-danger-foreground shadow-sm hover:bg-danger/90',
}
const SIZES = {
  sm: 'h-[var(--prm-control-sm)] min-w-[var(--prm-control-sm)] gap-1.5 px-3',
  md: 'h-[var(--prm-control-md)] min-w-[var(--prm-control-md)] gap-2 px-4',
}
</script>

<template>
  <button
    :type="props.type"
    :disabled="props.disabled || props.loading"
    :aria-busy="props.loading || undefined"
    class="inline-flex cursor-pointer select-none items-center justify-center whitespace-nowrap rounded-md text-sm font-medium transition-all active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50"
    :class="[VARIANTS[props.variant], SIZES[props.size]]"
  >
    <UiIcon v-if="props.loading" name="loader" class="size-3.5 animate-spin" />
    <span class="txt"><slot /></span>
  </button>
</template>
