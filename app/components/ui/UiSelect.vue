<script setup lang="ts">
import { SelectContent, SelectItem, SelectItemIndicator, SelectItemText, SelectPortal, SelectRoot, SelectTrigger, SelectValue, SelectViewport } from 'reka-ui'

defineOptions({ inheritAttrs: false })
defineProps<{ options: { value: string, label: string }[] }>()
const model = defineModel<string>({ default: '' })

// Reka rejects an empty item value, so the empty option travels as a token.
const EMPTY = '__empty__'
const inner = computed({
  get: () => (model.value === '' ? EMPTY : model.value),
  set: (value: string) => {
    model.value = value === EMPTY ? '' : value
  },
})
</script>

<template>
  <SelectRoot v-model="inner">
    <SelectTrigger
      v-bind="$attrs"
      class="group inline-flex h-[var(--prm-control-sm)] cursor-pointer items-center justify-between gap-2 rounded-md border border-input bg-background px-3 text-sm text-foreground"
    >
      <SelectValue />
      <UiIcon name="chevron-down" class="text-muted-foreground transition-transform group-data-[state=open]:rotate-180" />
    </SelectTrigger>
    <SelectPortal>
      <SelectContent
        position="popper"
        :side-offset="4"
        class="z-50 min-w-[var(--reka-select-trigger-width)] overflow-hidden rounded-md border border-border bg-card text-foreground shadow-soft"
      >
        <SelectViewport class="p-1">
          <SelectItem
            v-for="option in options"
            :key="option.value"
            :value="option.value === '' ? EMPTY : option.value"
            class="relative flex cursor-pointer select-none items-center rounded-sm py-1.5 pl-7 pr-3 text-sm outline-none data-[highlighted]:bg-muted"
          >
            <SelectItemIndicator class="absolute left-2 inline-flex">
              <UiIcon name="check" />
            </SelectItemIndicator>
            <SelectItemText>{{ option.label }}</SelectItemText>
          </SelectItem>
        </SelectViewport>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>
