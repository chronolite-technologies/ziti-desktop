<script setup lang="ts">
/**
 * Round power button that replaces an on/off switch.
 *
 * The control is a native `<button>` with `aria-pressed`, so keyboard and
 * screen readers treat it as a toggle. `label` adds visible text next to it;
 * without it the caller passes `aria-label`.
 */
const props = withDefaults(defineProps<{ modelValue?: boolean, label?: string, disabled?: boolean }>(), {
  modelValue: false,
  label: undefined,
  disabled: false,
})
const emit = defineEmits<{ 'update:modelValue': [value: boolean] }>()
</script>

<template>
  <button
    type="button"
    class="power"
    :class="{ 'power--on': props.modelValue }"
    :aria-pressed="props.modelValue"
    :title="props.modelValue ? 'Switch off' : 'Switch on'"
    :disabled="props.disabled"
    @click="emit('update:modelValue', !props.modelValue)"
  >
    <span class="power__knob">
      <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
        <path d="M12 3v8" />
        <path d="M6.3 6.8a8 8 0 1 0 11.4 0" />
      </svg>
    </span>
    <span v-if="props.label" class="power__label">{{ props.label }}</span>
  </button>
</template>
