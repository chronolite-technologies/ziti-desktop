<script setup lang="ts">
import { CollapsibleContent, CollapsibleRoot, CollapsibleTrigger } from 'reka-ui'

defineProps<{ title: string }>()

const open = defineModel<boolean>('open', { default: false })
</script>

<template>
  <CollapsibleRoot v-model:open="open" class="rounded-lg border border-border bg-card">
    <CollapsibleTrigger class="group flex h-14 w-full cursor-pointer items-center justify-between rounded-lg px-4 text-left text-sm font-semibold text-muted-foreground hover:bg-muted/60">
      <span class="txt">{{ title }}</span>
      <UiIcon name="chevron-down" class="transition-transform group-data-[state=open]:rotate-180" />
    </CollapsibleTrigger>
    <CollapsibleContent>
      <slot />
    </CollapsibleContent>
  </CollapsibleRoot>
</template>
