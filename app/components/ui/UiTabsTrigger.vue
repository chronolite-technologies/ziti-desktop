<script setup lang="ts">
import { TabsTrigger } from 'reka-ui'

defineProps<{ value: string }>()
</script>

<template>
  <TabsTrigger
    :value="value"
    class="-mb-px cursor-pointer border-b-2 border-transparent px-4 py-2 text-sm text-muted-foreground transition-colors hover:text-foreground data-[state=active]:border-primary data-[state=active]:font-semibold data-[state=active]:text-foreground"
  >
    <span class="txt"><slot /></span>
  </TabsTrigger>
</template>
