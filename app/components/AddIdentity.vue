<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { computed, ref } from 'vue'
import { controllerOfToken, nameFromTokenFile, validIdentityName } from '../identities.mjs'

const emit = defineEmits<{ added: [] }>()

const newName = ref('')
const jwt = ref('')
const tokenFile = ref('')
const addError = ref<string | null>(null)
const adding = ref(false)
const controller = computed(() => jwt.value ? controllerOfToken(jwt.value) : null)

async function pickToken(event: Event) {
  const file = (event.target as HTMLInputElement).files?.[0]
  addError.value = null
  if (!file)
    return
  tokenFile.value = file.name
  jwt.value = await file.text()
  if (!newName.value)
    newName.value = nameFromTokenFile(file.name)
}

async function add() {
  addError.value = null
  if (!validIdentityName(newName.value)) {
    addError.value = 'Use 1 to 64 letters, digits, ".", "_" or "-", not starting with ".".'
    return
  }
  adding.value = true
  try {
    await invoke('add_identity', { name: newName.value, jwt: jwt.value })
    jwt.value = ''
    newName.value = ''
    tokenFile.value = ''
    emit('added')
  }
  catch (e) {
    addError.value = String(e)
  }
  finally {
    adding.value = false
  }
}
</script>

<template>
  <form class="id-add" @submit.prevent="add">
    <label class="id-add__file" :class="{ 'id-add__file--picked': tokenFile }" title="The .jwt enrollment token you got from your Ziti admin.">
      <input type="file" accept=".jwt,.txt" class="visually-hidden" @change="pickToken">
      <UiIcon v-if="tokenFile" name="check" />
      <svg v-else class="id-add__plus" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round">
        <path d="M12 5v14M5 12h14" />
      </svg>
      <span class="id-add__file-text">{{ tokenFile || 'Add identity' }}</span>
    </label>
    <template v-if="tokenFile">
      <UiInput v-model="newName" size="sm" placeholder="Name" aria-label="Name of the new identity" class="id-add__name" />
      <UiButton size="sm" type="submit" :disabled="!jwt || !newName || adding">
        {{ adding ? 'Enrolling…' : 'Add identity' }}
      </UiButton>
    </template>
    <p v-if="tokenFile" class="id-add__controller">
      {{ controller ? `Controller: ${controller}` : 'The token names no controller address.' }}
    </p>
    <p v-if="addError" class="form-error">
      {{ addError }}
    </p>
  </form>
</template>
