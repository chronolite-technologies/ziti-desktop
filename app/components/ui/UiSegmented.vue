<script setup lang="ts">
import { ToggleGroupItem, ToggleGroupRoot } from 'reka-ui'

defineProps<{ options: { value: string, label: string }[] }>()

const model = defineModel<string>({ required: true })

// Reka clears the value when the active item is clicked again; keep one selected.
function select(value: unknown) {
  if (typeof value === 'string' && value !== '')
    model.value = value
}
</script>

<template>
  <ToggleGroupRoot
    type="single"
    :model-value="model"
    class="inline-flex w-fit self-start items-center gap-0.5 rounded-md border border-border bg-muted p-0.5"
    @update:model-value="select"
  >
    <ToggleGroupItem
      v-for="option in options"
      :key="option.value"
      :value="option.value"
      class="inline-flex min-h-7 cursor-pointer items-center justify-center whitespace-nowrap rounded-sm px-3 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring data-[state=on]:bg-primary data-[state=on]:text-primary-foreground data-[state=on]:shadow-sm"
    >
      <span class="txt">{{ option.label }}</span>
    </ToggleGroupItem>
  </ToggleGroupRoot>
</template>
