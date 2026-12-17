<script setup lang="ts">
import { TabsList } from 'reka-ui'
</script>

<template>
  <TabsList class="flex shadow-[inset_0_-1px_0_var(--prm-border)]">
    <slot />
  </TabsList>
</template>
