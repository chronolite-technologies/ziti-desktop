<script setup lang="ts">
import type { IdentityView } from '../composables/useTunnelStatus'
import { computed, ref, watch } from 'vue'
import { useTunnelStatus } from '../composables/useTunnelStatus'
import { mfaStep } from '../health.mjs'

const props = defineProps<{ identity: IdentityView }>()
const emit = defineEmits<{ setup: [] }>()
const { mfaCode } = useTunnelStatus()

const step = computed(() => mfaStep(props.identity))
const code = ref('')
const busy = ref(false)
const failed = ref(false)
const failure = ref<string | null>(null)

watch(() => props.identity.identifier, () => {
  code.value = ''
  failed.value = false
})

async function sendCode() {
  busy.value = true
  try {
    const result = await mfaCode(props.identity, code.value, false)
    failed.value = !result.ok
    failure.value = result.message
    if (!failed.value)
      code.value = ''
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <UiAlert v-if="step === 'enroll'" tone="warning" class="mfa-alert">
    <div class="mfa-alert__row">
      <div>
        <strong>MFA setup needed</strong>
        <p>This identity needs an authenticator app before its services connect.</p>
      </div>
      <UiButton size="sm" @click="emit('setup')">
        Set up MFA
      </UiButton>
    </div>
  </UiAlert>

  <UiAlert v-else-if="step === 'code' || step === 'renew'" :tone="step === 'code' ? 'warning' : 'info'" class="mfa-alert">
    <form class="mfa-alert__row" @submit.prevent="sendCode">
      <div>
        <strong>{{ step === 'code' ? 'MFA code needed' : 'MFA code due soon' }}</strong>
        <p>Enter the current code from your authenticator app.</p>
      </div>
      <div class="mfa-alert__form">
        <UiInput
          v-model="code"
          size="sm"
          inputmode="numeric"
          autocomplete="one-time-code"
          maxlength="16"
          placeholder="123456"
          aria-label="MFA code"
          :error="failed"
          class="mfa-alert__code"
          @input="failed = false"
        />
        <UiButton size="sm" type="submit" :loading="busy" :disabled="code.trim().length < 6">
          Send
        </UiButton>
      </div>
    </form>
    <p v-if="failed" class="mfa-alert__error">
      {{ failure ?? 'The code was not accepted. Wait for the next code and try again.' }}
    </p>
  </UiAlert>
</template>

<style scoped>
.mfa-alert { margin-block: .5rem 1rem; }
.mfa-alert p { margin: .125rem 0 0; color: var(--prm-fg-muted); font-size: var(--prm-text-sm); }
.mfa-alert__row { display: flex; gap: 1rem; align-items: center; justify-content: space-between; flex-wrap: wrap; }
.mfa-alert__form { display: flex; gap: .5rem; align-items: center; }
.mfa-alert__code { width: 8rem; font-variant-numeric: tabular-nums; letter-spacing: .1em; }
.mfa-alert__error { color: var(--prm-danger) !important; }
</style>
