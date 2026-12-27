<script setup lang="ts">
import type { EnrollmentView, IdentityView } from '../composables/useTunnelStatus'
import { computed, nextTick, ref, watch } from 'vue'
import { useTunnelStatus } from '../composables/useTunnelStatus'
import { groupKey } from '../health.mjs'

const props = defineProps<{ identity: IdentityView, open: boolean }>()
const emit = defineEmits<{ 'update:open': [boolean] }>()
const { mfaEnroll, mfaCode } = useTunnelStatus()

type Step = 'loading' | 'scan' | 'codes' | 'confirm' | 'done' | 'failed'
const STEPS: { key: Step, label: string }[] = [
  { key: 'scan', label: 'Scan' },
  { key: 'codes', label: 'Recovery codes' },
  { key: 'confirm', label: 'Confirm' },
]

const codeInput = ref<{ $el?: HTMLElement } | null>(null)
const step = ref<Step>('loading')
// The enrollment holds the TOTP seed and the recovery codes: it lives only in
// this dialog and is dropped when the dialog closes.
const enrollment = ref<EnrollmentView | null>(null)
const showKey = ref(false)
const stored = ref(false)
const code = ref('')
const busy = ref(false)
const rejected = ref(false)
const failure = ref<string | null>(null)
// Counts enrollment requests; a reply for an older request (dialog closed or
// identity changed meanwhile) is dropped.
let request = 0

const qrSrc = computed(() => enrollment.value
  ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(enrollment.value.qrSvg)}`
  : '')
const stepIndex = computed(() => STEPS.findIndex(s => s.key === step.value))

watch(() => props.open, (open) => {
  if (open)
    start()
})

watch(() => props.identity.identifier, close)

function clear() {
  request++
  enrollment.value = null
  showKey.value = false
  stored.value = false
  code.value = ''
  rejected.value = false
  step.value = 'loading'
}

async function start() {
  clear()
  const mine = request
  const reply = await mfaEnroll(props.identity)
  if (mine !== request)
    return
  enrollment.value = reply
  step.value = reply ? 'scan' : 'failed'
}

function close() {
  clear()
  emit('update:open', false)
}

function next() {
  if (step.value === 'scan' && enrollment.value?.recoveryCodes.length)
    step.value = 'codes'
  else
    goConfirm()
}

async function goConfirm() {
  step.value = 'confirm'
  await nextTick()
  codeInput.value?.$el?.focus()
}

async function confirm() {
  busy.value = true
  try {
    const result = await mfaCode(props.identity, code.value, true)
    rejected.value = !result.ok
    failure.value = result.message
    if (!rejected.value) {
      enrollment.value = null
      step.value = 'done'
    }
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <UiDialog :open="open" title="Set up MFA" :description="identity.name" @update:open="!$event && close()">
    <ol v-if="stepIndex >= 0" class="mfa-setup__steps" aria-label="Progress">
      <li
        v-for="(s, i) in STEPS"
        :key="s.key"
        :class="{ 'is-done': i < stepIndex, 'is-current': i === stepIndex }"
        :aria-current="i === stepIndex ? 'step' : undefined"
      >
        <span class="mfa-setup__dot">{{ i + 1 }}</span>{{ s.label }}
      </li>
    </ol>

    <div class="mfa-setup__body">
      <p v-if="step === 'loading'" class="muted">
        Asking the Tunnel for a new key...
      </p>

      <p v-else-if="step === 'failed'">
        The Tunnel could not start the MFA setup. Check that the identity is on and logged in, then try again.
      </p>

      <template v-else-if="step === 'scan' && enrollment">
        <p>Scan this QR code with an authenticator app, for example Aegis, 2FAS or Google Authenticator.</p>
        <p class="muted">
          After setup, every login of this identity asks for a code.
        </p>
        <div class="mfa-setup__qr">
          <img :src="qrSrc" alt="QR code for the authenticator app" width="200" height="200">
        </div>
        <button type="button" class="mfa-setup__link" @click="showKey = !showKey">
          {{ showKey ? 'Hide the key' : 'Cannot scan? Enter the key by hand' }}
        </button>
        <code v-if="showKey" class="mfa-setup__key">{{ groupKey(enrollment.secret) }}</code>
      </template>

      <template v-else-if="step === 'codes' && enrollment">
        <p>Store these recovery codes in your password manager. Each code replaces a lost phone once. The app does not show them again.</p>
        <ul class="mfa-setup__codes">
          <li v-for="c in enrollment.recoveryCodes" :key="c">
            <code>{{ c }}</code>
          </li>
        </ul>
        <label class="mfa-setup__check">
          <input v-model="stored" type="checkbox">
          I stored the recovery codes
        </label>
      </template>

      <form v-else-if="step === 'confirm'" id="mfa-setup__form" class="mfa-setup__confirm" @submit.prevent="confirm">
        <p>Enter the 6-digit code your authenticator app shows now.</p>
        <UiInput
          ref="codeInput"
          v-model="code"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength="6"
          placeholder="123456"
          aria-label="MFA code"
          :error="rejected"
          class="mfa-setup__code"
          @input="rejected = false"
        />
        <p v-if="rejected" class="mfa-setup__error">
          {{ failure ?? 'The code was not accepted. Check the time on your phone and try the next code.' }}
        </p>
      </form>

      <div v-else-if="step === 'done'" class="mfa-setup__done">
        <UiIcon name="check" />
        <p>MFA is active for {{ identity.name }}. The Tunnel asks for a code when a service needs one.</p>
      </div>
    </div>

    <template #footer>
      <template v-if="step === 'done' || step === 'failed'">
        <UiButton v-if="step === 'failed'" variant="ghost" @click="start">
          Try again
        </UiButton>
        <UiButton @click="close">
          Close
        </UiButton>
      </template>
      <template v-else>
        <UiButton variant="ghost" :disabled="busy" @click="close">
          Cancel
        </UiButton>
        <UiButton v-if="step === 'codes'" variant="ghost" @click="step = 'scan'">
          Back
        </UiButton>
        <UiButton v-if="step === 'confirm'" variant="ghost" :disabled="busy" @click="step = enrollment?.recoveryCodes.length ? 'codes' : 'scan'">
          Back
        </UiButton>
        <UiButton v-if="step === 'scan'" @click="next">
          Next
        </UiButton>
        <UiButton v-if="step === 'codes'" :disabled="!stored" @click="next">
          Next
        </UiButton>
        <UiButton v-if="step === 'confirm'" type="submit" form="mfa-setup__form" :loading="busy" :disabled="!/^\d{6}$/.test(code.trim())">
          Activate MFA
        </UiButton>
      </template>
    </template>
  </UiDialog>
</template>

<style scoped>
.mfa-setup__steps { display: flex; gap: 1rem; list-style: none; padding: 0; margin: 0; font-size: var(--prm-text-sm); color: var(--prm-fg-muted); }
.mfa-setup__steps li { display: flex; align-items: center; gap: .375rem; }
.mfa-setup__steps .is-current { color: var(--prm-fg); font-weight: 600; }
.mfa-setup__dot { display: inline-grid; place-items: center; width: 1.25rem; height: 1.25rem; border-radius: 999px; border: 1px solid var(--prm-border); font-size: .75rem; }
.is-current .mfa-setup__dot { background: var(--prm-primary); border-color: var(--prm-primary); color: var(--prm-bg); }
.is-done .mfa-setup__dot { border-color: var(--prm-primary); color: var(--prm-primary); }
.mfa-setup__body { line-height: 1.5; min-height: 6rem; }
.mfa-setup__body p { margin: 0 0 .75rem; }
.mfa-setup__qr { display: grid; place-items: center; margin: .25rem auto .75rem; padding: .75rem; width: max-content; background: #fff; border-radius: var(--prm-radius-md, .5rem); }
.mfa-setup__qr img { display: block; }
.mfa-setup__link { background: none; border: 0; padding: 0; color: var(--prm-primary); cursor: pointer; font: inherit; font-size: var(--prm-text-sm); }
.mfa-setup__link:focus-visible { outline: 2px solid var(--prm-border-focus); outline-offset: 2px; }
.mfa-setup__key { display: block; margin-top: .5rem; padding: .5rem .75rem; background: var(--prm-bg-muted); border-radius: var(--prm-radius-sm, .25rem); font-size: 1rem; letter-spacing: .05em; user-select: all; word-break: break-word; }
.mfa-setup__codes { display: grid; grid-template-columns: repeat(2, 1fr); gap: .375rem 1rem; list-style: none; margin: 0 0 1rem; padding: .75rem; background: var(--prm-bg-muted); border-radius: var(--prm-radius-sm, .25rem); user-select: all; }
.mfa-setup__check { display: flex; align-items: center; gap: .5rem; cursor: pointer; }
.mfa-setup__code { width: 9rem; font-size: 1.25rem; letter-spacing: .2em; font-variant-numeric: tabular-nums; }
.mfa-setup__error { margin-top: .5rem !important; color: var(--prm-danger); font-size: var(--prm-text-sm); }
.mfa-setup__done { display: flex; gap: .75rem; align-items: flex-start; color: var(--prm-fg); }
.mfa-setup__done :deep(svg) { color: var(--prm-success, var(--prm-primary)); flex: none; margin-top: .2rem; }
</style>
