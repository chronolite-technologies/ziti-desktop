<script setup lang="ts">
defineProps<{ title: string, description?: string }>()
</script>

<template>
  <div class="mx-auto flex max-w-80 flex-col items-center gap-3 py-8 text-center">
    <span class="inline-flex size-12 items-center justify-center rounded-full bg-muted text-xl text-muted-foreground">
      <UiIcon name="inbox" />
    </span>
    <h3 class="text-lg font-semibold">
      {{ title }}
    </h3>
    <p v-if="description" class="text-sm text-muted-foreground">
      {{ description }}
    </p>
    <slot />
  </div>
</template>
