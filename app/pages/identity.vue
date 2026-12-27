<script setup lang="ts">
import { computed, ref } from 'vue'
import { navigateTo, useRoute, useSeoMeta } from '#imports'
import { useTunnelStatus } from '../composables/useTunnelStatus'
import { authText, fileName, healthBadge, mfaDueText, mfaStep } from '../health.mjs'
import { filterServices } from '../identities.mjs'

const route = useRoute()
const { status, error, loginBusy, loginButton, actionError, login, setEnabled, remove } = useTunnelStatus()
const identity = computed(() => status.value?.identities.find(i => i.identifier === route.query.id))
const loginEnd = computed(() => {
  const end = identity.value?.loginEndsAt
  return end == null ? null : new Date(end * 1000).toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })
})
const badge = computed(() => identity.value ? healthBadge(identity.value.health) : null)
/** The search field shows from this many services on. */
const SEARCH_FROM = 7
const query = ref('')
const shown = computed(() => identity.value ? filterServices(identity.value.services, query.value) : [])
const removeOpen = ref(false)
const mfaOpen = ref(false)
const mfaStepNow = computed(() => identity.value ? mfaStep(identity.value) : null)
const mfaDue = computed(() => identity.value ? mfaDueText(identity.value.mfa) : null)

async function confirmRemove() {
  if (identity.value && await remove(identity.value))
    await navigateTo('/')
}

useSeoMeta({ title: () => identity.value?.name ?? 'Identity', description: 'Services of one identity.' })
</script>

<template>
  <section class="detail">
    <UiAlert v-if="error" tone="danger">
      {{ error }}
    </UiAlert>
    <UiAlert v-if="actionError" tone="danger" compact>
      {{ actionError }}
    </UiAlert>
    <header class="detail__head">
      <div class="detail__title">
        <NuxtLink to="/" class="back-button" aria-label="Back to identities" title="Back to identities">
          <UiIcon name="chevron-left" />
        </NuxtLink>
        <div class="identity__title">
          <h1 class="identity__name">
            {{ identity?.name ?? 'Identity' }}
          </h1>
          <span v-if="identity" class="muted identity__file">{{ fileName(identity.identifier) }}</span>
          <span v-if="identity && authText(identity.auth)" class="muted identity__auth">{{ authText(identity.auth) }}</span>
          <span v-if="loginEnd && identity?.loginEndExact" class="muted identity__auth" title="Refresh limit read from the tunnel diagnostics; it moves forward while the tunnel keeps refreshing the login">Login valid until {{ loginEnd }}</span>
          <span v-else-if="loginEnd" class="muted identity__auth" title="Estimate: login start plus the longest login span the app has seen">Login valid until about {{ loginEnd }}</span>
          <span v-if="mfaDue" class="muted identity__auth">{{ mfaDue }}</span>
        </div>
      </div>
      <div v-if="identity" class="identity__controls">
        <UiBadge v-if="badge" :tone="badge.tone" class="nowrap">
          {{ badge.label }}
        </UiBadge>
        <UiButton
          v-if="loginButton(identity)"
          size="sm"
          :disabled="loginBusy.has(identity.identifier)"
          @click="login(identity)"
        >
          {{ loginButton(identity)!.label }}
        </UiButton>
        <UiButton
          v-if="mfaStepNow === 'offer'"
          size="sm"
          :variant="identity.mfa.postureRequired ? 'primary' : 'soft'"
          :title="identity.mfa.postureRequired ? 'A service of this identity needs an MFA code' : 'Optional: after setup, every login of this identity asks for a code'"
          @click="mfaOpen = true"
        >
          Set up MFA
        </UiButton>
        <PowerToggle
          :model-value="identity.active"
          :aria-label="`${identity.name} on`"
          @update:model-value="(on: boolean) => setEnabled(identity!, on)"
        />
        <button type="button" class="icon-btn icon-btn--danger" aria-label="Remove identity" title="Remove identity" @click="removeOpen = true">
          <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3" />
          </svg>
        </button>
      </div>
    </header>
    <MfaCodeAlert v-if="identity" :identity="identity" @setup="mfaOpen = true" />
    <MfaSetupDialog v-if="identity" v-model:open="mfaOpen" :identity="identity" />
    <p v-if="!status && !error" class="muted">
      Reading Tunnel status...
    </p>
    <UiEmptyState v-else-if="status && !identity" title="Identity not found" description="The Tunnel daemon no longer lists this identity." />
    <template v-else-if="identity?.services.length">
      <div v-if="identity.services.length >= SEARCH_FROM" class="detail__search">
        <UiSearchInput v-model="query" placeholder="Search services, addresses or ports" label="Search services" />
      </div>
      <ServiceList :identity="identity" :services="shown" />
      <UiEmptyState v-if="!shown.length" title="No match" description="Change the search or the filter.">
        <UiButton size="sm" variant="soft" @click="query = ''">
          Reset filter
        </UiButton>
      </UiEmptyState>
    </template>
    <p v-else-if="identity" class="muted">
      No services
    </p>
    <UiConfirmDialog
      v-model:open="removeOpen"
      destructive
      :title="`Remove ${identity?.name ?? ''}?`"
      message="The Tunnel deletes this identity. You need a new token to add it again. This action cannot be undone."
      confirm-label="Remove"
      @confirm="confirmRemove"
    />
  </section>
</template>
