<script setup lang="ts">
import type { AddressView, IdentityView, ServiceView } from '../composables/useTunnelStatus'
import { invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'

const props = defineProps<{ identity: IdentityView, services: ServiceView[] }>()
const openError = ref<string | null>(null)

async function openAddress(service: ServiceView, address: AddressView) {
  openError.value = null
  try {
    await invoke('open_service', { identifier: props.identity.identifier, service: service.name, address: address.text })
  }
  catch (e) {
    openError.value = String(e)
  }
}
</script>

<template>
  <UiAlert v-if="openError" tone="danger" compact>
    {{ openError }}
  </UiAlert>
  <ul class="service-grid">
    <li v-for="svc in services" :key="svc.name">
      <UiCard class="service-card">
        <div class="service-card__head">
          <h2 class="service__name">
            {{ svc.name }}
          </h2>
          <div class="service__meta">
            <UiBadge v-for="p in svc.ports" :key="p" size="xs">
              {{ p }}/{{ svc.protocols.join('+') || 'tcp' }}
            </UiBadge>
            <UiBadge v-if="svc.accessible === false" size="xs" tone="warning">
              not accessible
            </UiBadge>
          </div>
        </div>
        <ul class="service__addr">
          <li v-for="a in svc.addresses" :key="a.text">
            <button
              v-if="a.link"
              type="button"
              class="addr-link"
              :title="`Open ${a.link} in the browser`"
              @click="openAddress(svc, a)"
            >
              <code>{{ a.text }}</code>
            </button>
            <code v-else>{{ a.text }}</code>
          </li>
        </ul>
      </UiCard>
    </li>
  </ul>
</template>
