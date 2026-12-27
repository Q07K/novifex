<script setup>
// Asks for a path and writes one version into the folder of the chat.
import { computed, ref, watch } from 'vue'
import { ask } from '../engine.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { t } from './texts.js'

const props = defineProps({ chat: { type: String, required: true }, folder: { type: String, default: '' }, name: { type: String, required: true }, kind: { type: String, required: true }, version: { type: Number, required: true } })
const emit = defineEmits(['close', 'saved'])

const END = { html: '.html', svg: '.svg', markdown: '.md', mermaid: '.mmd', code: '.txt' }
const path = ref(props.name + (END[props.kind] ?? '.txt'))
const there = ref('')
const error = ref('')
watch(path, () => (error.value = ''))
const busy = ref(false)
const isThere = computed(() => there.value !== '' && there.value === path.value.trim())

async function save() {
  busy.value = true
  error.value = ''
  try {
    const wanted = path.value.trim()
    const [written] = await ask('design', 'export', { chat: props.chat, name: props.name, version: props.version, path: wanted, replace: isThere.value })
    if (written) emit('saved', written)
    else there.value = wanted
  } catch (failed) {
    error.value = failed.message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Dialog :title="t('export')" @close="emit('close')">
    <form id="save-into" class="form" @submit.prevent="save">
      <p class="muted">{{ t('exportText', { n: version, folder }) }}</p>
      <Field v-slot="{ id, invalid, described }" :label="t('path')" :error="error">
        <input :id="id" v-model="path" class="input" required spellcheck="false" :aria-invalid="invalid" :aria-describedby="described" />
      </Field>
      <Banner v-if="isThere" tone="warning" :text="t('exists', { path: there })" />
    </form>
    <template #actions>
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button type="submit" form="save-into" :kind="isThere ? 'danger' : 'primary'" :busy="busy" :disabled="!path.trim()">{{ isThere ? t('replace') : t('save') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-12);
  overflow-wrap: anywhere;
}
</style>
