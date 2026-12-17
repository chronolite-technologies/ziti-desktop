<script setup lang="ts">
defineProps<{ placeholder?: string, label: string }>()

const model = defineModel<string>({ default: '' })
</script>

<template>
  <div class="flex h-9 items-center gap-2 rounded-md border border-border bg-muted/30 px-3 text-sm">
    <UiIcon name="search" class="text-muted-foreground" />
    <input
      v-model="model"
      type="search"
      :placeholder="placeholder"
      :aria-label="label"
      class="ui-search min-w-0 flex-1 bg-transparent text-foreground placeholder:text-muted-foreground"
      @keydown.esc="model = ''"
    >
    <button
      v-if="model"
      type="button"
      aria-label="Clear search"
      class="inline-flex cursor-pointer rounded-sm text-muted-foreground hover:text-foreground"
      @click="model = ''"
    >
      <UiIcon name="x" />
    </button>
  </div>
</template>

<style scoped>
.ui-search::-webkit-search-cancel-button {
  display: none;
}
</style>
