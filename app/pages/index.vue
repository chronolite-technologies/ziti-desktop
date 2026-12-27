<script setup lang="ts">
import type { StatusView } from '../composables/useTunnelStatus'
import { computed, ref } from 'vue'
import { useSeoMeta } from '#imports'
import { useTunnelStatus } from '../composables/useTunnelStatus'
import { describeOverlap, fileName, healthBadge, identitiesNeedingAttention, loginEndText, overlapKey, serviceSummary } from '../health.mjs'

useSeoMeta({ title: 'Ziti Desktop', description: 'Tunnel status per identity.' })

const { status, error, paused, pauseBusy, loginBusy, loginButton, actionError, login, refresh, togglePause, setEnabled } = useTunnelStatus()

function summary(s: StatusView) {
  const n = identitiesNeedingAttention(s.identities).length
  return `${s.identities.length} identities${n ? `, ${n} need attention` : ''}`
}

// Open state of each overlap list, keyed by overlapKey.
const expanded = ref<Record<string, boolean>>({})
const rows = computed(() => (status.value?.identities ?? []).map(i => ({ i, badge: healthBadge(i.health) })))
// Time only for today, date and time otherwise.
function shortTime(ms: number) {
  const d = new Date(ms)
  return d.toDateString() === new Date().toDateString()
    ? d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
    : d.toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })
}
const overlaps = computed(() => (status.value?.overlaps ?? []).map(o => ({ o, key: overlapKey(o), ...describeOverlap(o) })))
</script>

<template>
  <section class="status">
    <header class="page-head">
      <div>
        <h1 class="page-title">
          Identities
        </h1>
        <p v-if="status && !error" class="muted">
          {{ summary(status) }}
        </p>
      </div>
      <AddIdentity v-if="status && !error" class="page-head__add" @added="refresh" />
      <PowerToggle
        v-if="status && !error"
        class="power--tunnel"
        :model-value="!paused"
        :disabled="pauseBusy"
        :aria-label="paused ? 'Tunnel stopped' : 'Tunnel running'"
        @update:model-value="togglePause"
      />
    </header>
    <UiAlert v-if="actionError" tone="danger" compact>
      {{ actionError }}
    </UiAlert>
    <UiAlert v-if="error" tone="danger">
      {{ error }}
    </UiAlert>
    <template v-else-if="status">
      <UiAlert v-for="{ o, key, title, body } in overlaps" :key="key" tone="warning" :title="title" class="overlap">
        <p class="overlap__body">
          {{ body }}
        </p>
        <UiCollapse
          v-model:open="expanded[key]"
          :title="`Show the ${o.coveredNames.length === 1 ? 'entry' : `${o.coveredNames.length} entries`}`"
        >
          <ul class="chips">
            <li v-for="n in o.coveredNames" :key="n">
              <code>{{ n }}</code>
            </li>
          </ul>
        </UiCollapse>
      </UiAlert>
      <UiAlert v-if="!status.daemon.supported" tone="warning" title="Update the Tunnel">
        The Tunnel reports version {{ status.daemon.version || 'unknown' }}. This app needs {{ status.daemon.minimum }} or newer.
        Update the package <code>ziti-edge-tunnel</code> with the package manager of your system.
      </UiAlert>
      <UiAlert v-for="id in status.overlapCheckIncomplete" :key="`incomplete|${id}`" tone="warning" compact>
        {{ fileName(id) }} lists very many addresses. The app checked only part of them for overlaps.
      </UiAlert>
      <UiCard class="panel">
        <p v-if="!status.identities.length" class="muted">
          The Tunnel has no identities yet. Add one with "Add identity" above.
        </p>
        <ul class="id-list">
          <li v-for="{ i, badge } in rows" :key="i.identifier" class="id-row">
            <div class="id-row__text">
              <NuxtLink :to="{ path: '/identity', query: { id: i.identifier } }" class="id-row__link">
                {{ i.name }}
              </NuxtLink>
              <span class="id-row__meta">
                <UiBadge v-if="badge" :tone="badge.tone" size="xs" class="nowrap">
                  {{ badge.label }}
                </UiBadge>
                <span class="muted">{{ serviceSummary(i.services) }}</span>
                <span class="muted">{{ fileName(i.identifier) }}</span>
              </span>
              <span v-if="loginEndText(i, shortTime)" class="muted id-row__login" :title="i.loginEndExact ? 'Read from the tunnel diagnostics' : 'Estimate from the longest login span seen'">{{ loginEndText(i, shortTime) }}</span>
            </div>
            <UiButton
              v-if="loginButton(i)"
              size="sm"
              class="id-row__action"
              :disabled="loginBusy.has(i.identifier)"
              @click="login(i)"
            >
              {{ loginButton(i)!.label }}
            </UiButton>
            <PowerToggle
              class="id-row__action"
              :model-value="i.active"
              :aria-label="`${i.name} on`"
              @update:model-value="(on: boolean) => setEnabled(i, on)"
            />
            <UiIcon name="chevron-right" class="id-row__chevron" aria-hidden="true" />
          </li>
        </ul>
      </UiCard>
    </template>
    <p v-else class="muted">
      Reading Tunnel status...
    </p>
  </section>
</template>
