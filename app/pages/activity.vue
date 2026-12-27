<script setup lang="ts">
import type { UnlistenFn } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useSeoMeta } from '#imports'
import { filterByName, filterEntries, formatTime, levelName, levelTone, routerNames } from '../activity.mjs'
import { useTunnelStatus } from '../composables/useTunnelStatus'

useSeoMeta({ title: 'Activity', description: 'Tunnel events and service log.' })

interface EventEntry { timeMs: number, identity: string, text: string }
interface JournalLine { timeMs: number, level: number, message: string }

/** Number of service log lines read per load. */
const JOURNAL_LINES = 500

const tab = ref('events')
const query = ref('')
const events = ref<EventEntry[]>([])
const journal = ref<JournalLine[]>([])
const journalError = ref<string | null>(null)
const maxLevel = ref('6')
const loading = ref(false)
let unlisten: UnlistenFn | undefined
let unmounted = false

const levels = [
  { value: '3', label: 'Errors' },
  { value: '4', label: 'Warnings and errors' },
  { value: '6', label: 'Info and above' },
  { value: '7', label: 'Everything (debug)' },
]

const shownEvents = computed(() => filterEntries(events.value, query.value))
const router = ref('')
const service = ref('')
const { status } = useTunnelStatus()
const serviceList = computed(() =>
  [...new Set(status.value?.identities.flatMap(i => i.services.map(v => v.name)) ?? [])].sort())

const routerOptions = computed(() => [
  { value: '', label: 'All routers' },
  ...routerNames(journal.value).map(n => ({ value: n, label: n })),
])
const serviceOptions = computed(() => [
  { value: '', label: 'All services' },
  ...serviceList.value.map(n => ({ value: n, label: n })),
])

const shownJournal = computed(() =>
  filterEntries(filterByName(filterByName(journal.value, router.value), service.value), query.value))

async function loadEvents() {
  events.value = await invoke<EventEntry[]>('activity_events').catch(() => [])
}

async function loadJournal() {
  loading.value = true
  try {
    journal.value = await invoke<JournalLine[]>('tunnel_journal', { lines: JOURNAL_LINES, maxLevel: Number(maxLevel.value) })
    journalError.value = null
  }
  catch (e) {
    journalError.value = String(e)
  }
  finally {
    loading.value = false
  }
}

watch(maxLevel, loadJournal)
watch(tab, (t) => {
  if (t === 'journal')
    void loadJournal()
})

onMounted(async () => {
  await loadEvents()
  const stop = await listen('activity', loadEvents).catch(() => undefined)
  // The page may have closed while listen() was pending.
  if (unmounted)
    stop?.()
  else
    unlisten = stop
})
onBeforeUnmount(() => {
  unmounted = true
  unlisten?.()
})
</script>

<template>
  <section class="activity">
    <header class="page-head">
      <h1 class="page-title">
        Activity
      </h1>
      <p class="muted">
        Tunnel events and service log
      </p>
    </header>

    <UiCard class="panel">
      <UiTabs v-model="tab">
        <UiTabsList>
          <UiTabsTrigger value="events">
            Events
          </UiTabsTrigger>
          <UiTabsTrigger value="journal">
            Service log
          </UiTabsTrigger>
        </UiTabsList>

        <div class="activity__panel">
          <div class="activity__tools">
            <UiSearchInput v-model="query" placeholder="Filter" label="Filter" class="activity__filter" />
            <template v-if="tab === 'journal'">
              <UiSelect v-model="router" :options="routerOptions" aria-label="Edge router" />
              <UiSelect v-model="service" :options="serviceOptions" aria-label="Service" />
              <UiSelect v-model="maxLevel" :options="levels" aria-label="Level" />
              <UiButton size="sm" variant="soft" :disabled="loading" @click="loadJournal">
                Reload
              </UiButton>
            </template>
          </div>

          <UiTabsContent value="events">
            <p class="muted activity__hint">
              Events the Tunnel reported since the app started. Up to 500 entries.
            </p>
            <p v-if="!shownEvents.length" class="muted">
              No events yet.
            </p>
            <ol class="log">
              <li v-for="(e, i) in shownEvents" :key="i" class="log__row">
                <time class="log__time">{{ formatTime(e.timeMs) }}</time>
                <span class="log__who" :title="e.identity">{{ e.identity }}</span>
                <span class="log__msg">{{ e.text }}</span>
              </li>
            </ol>
          </UiTabsContent>

          <UiTabsContent value="journal">
            <p class="muted activity__hint">
              Newest {{ JOURNAL_LINES }} lines of the Tunnel service log (ziti-edge-tunnel), newest first.
            </p>
            <UiAlert v-if="journalError" tone="danger">
              {{ journalError }}
            </UiAlert>
            <ol class="log">
              <li v-for="(l, i) in shownJournal" :key="i" class="log__row log__row--journal">
                <time class="log__time">{{ formatTime(l.timeMs) }}</time>
                <UiBadge :tone="levelTone(l.level)" size="xs" class="log__who">
                  {{ levelName(l.level) }}
                </UiBadge>
                <code class="log__msg" :class="`log__msg--${levelTone(l.level)}`">{{ l.message }}</code>
              </li>
            </ol>
          </UiTabsContent>
        </div>
      </UiTabs>
    </UiCard>
  </section>
</template>
