<script setup lang="ts">
import { SwitchRoot, SwitchThumb } from 'reka-ui'

const model = defineModel<boolean>({ default: false })
</script>

<template>
  <label class="ui-switch inline-flex cursor-pointer items-center gap-3 text-sm">
    <SwitchRoot
      v-model="model"
      class="relative h-6 w-11 shrink-0 cursor-pointer rounded-full bg-input transition-colors data-[state=checked]:bg-primary"
    >
      <SwitchThumb class="block size-5 translate-x-0.5 rounded-full bg-white shadow-sm transition-transform data-[state=checked]:translate-x-[1.375rem]" />
    </SwitchRoot>
    <span class="txt"><slot /></span>
  </label>
</template>
