<script setup>
// A message of the person. It can be changed and sent again.
import { GitFork, Pencil, MessageCirclePlus } from '../ui/icons.js'
import { computed, inject, nextTick, onMounted, reactive, ref, useTemplateRef } from 'vue'
import { unsavedWhile } from '../layout/unsaved.js'
import { startDrag } from '../pieces.js'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import { withoutBeside } from './beside.js'
import Copy from './Copy.vue'
import { land } from './flight.js'
import MessageBox from './MessageBox.vue'
import { modelOf, piecesOf } from './pictures.js'
import Pieces from './Pieces.vue'
import { taskOf } from './rows.js'
import { fromText, quoteOf } from './said.js'
import { t, timeOf } from './texts.js'

const props = defineProps({ row: { type: Object, required: true } })
const chat = inject('chat')
const message = computed(() => {
  const { text, pieces } = fromText(chat.view.value.card.kind === 'agent' ? taskOf(props.row.text) : props.row.text)
  // The same ids every time, or the pictures would be drawn anew whenever something happens in the chat.
  return { text, pieces: [...piecesOf(props.row.pictures).map((p, n) => ({ ...p, id: `picture-${n}` })), ...pieces] }
})
const isLong = computed(() => message.value.text.length > 1200 || message.value.text.split('\n').length > 14)
const open = computed(() => chat.opened.has(props.row.key))
const quote = () => quoteOf(message.value.text, t('fromYou'))

// Where the message box was just sent from, it turns into this.
const shown = useTemplateRef('shown')
onMounted(() => nextTick(() => land(shown.value, message.value.text)))

const editing = ref(null)
const files = ref(false)
const needs = ref([])
/** What was open when it was sent is no part of what the person wrote. */
const written = () => ({ ...message.value, pieces: withoutBeside(message.value.pieces) })
const edit = () => (editing.value = reactive(structuredClone(written())))
unsavedWhile(() => editing.value && JSON.stringify(editing.value) !== JSON.stringify(written()))
async function resend(draft) {
  await chat.resend(props.row.line, draft, files.value, needs.value)
  editing.value = null
}
</script>

<template>
  <div v-if="editing" class="editing" @keydown.esc.prevent="editing = null">
    <p class="caption muted">{{ t(row.line <= 1 ? 'editFirst' : 'editAbout') }}</p>
    <MessageBox v-model:needs="needs" :draft="editing" :submit="resend" :tools="chat.tools" :folder="chat.view.value.card.folder" :guest="row.line <= 1 ? chat.view.value.card.guest : ''" :choices="String(files)" :model="modelOf(chat.view.value.card)" :send-label="t('sendAgain')" focus>
      <template #tools><Check v-model="files">{{ t('editFiles') }}</Check></template>
      <template #buttons><Button @click="editing = null">{{ t('cancel') }}</Button></template>
    </MessageBox>
  </div>
  <div v-else ref="shown" class="message">
    <div class="bubble">
      <Pieces v-if="message.pieces.length" :pieces="message.pieces" />
      <div v-if="message.text" class="text" :class="{ cut: isLong && !open }">{{ message.text }}</div>
      <Button v-if="isLong" kind="quiet" size="small" :aria-expanded="open" @click="chat.toggle(row.key)">{{ t(open ? 'showLess' : 'showAll') }}</Button>
    </div>
    <div class="actions">
      <time class="caption muted numbers">{{ timeOf(row.at) }}</time>
      <Copy :text="message.text" />
      <Button v-if="chat.resend" kind="quiet" size="small" :icon="Pencil" :label="t('edit')" @click="edit" />
      <Button v-if="chat.fork" kind="quiet" size="small" :icon="GitFork" :label="t('forkAbout')" @click="chat.fork(row.line)" />
      <Button v-if="message.text" kind="quiet" size="small" :icon="MessageCirclePlus" :label="t('quoteDrag')" draggable="true" @dragstart="startDrag($event, quote())" @click="chat.quote(quote())" />
    </div>
  </div>
</template>

<style scoped>
.message {
  display: grid;
  gap: var(--space-4);
  justify-items: end;
}

.bubble {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  justify-items: start;
  max-width: min(var(--layout-reading), 88%);
  padding: var(--space-8) var(--space-12);
  border: 0;
  outline: var(--border-thin) solid transparent;
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-surface);
}

.text {
  font: var(--text-reading);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.cut {
  overflow: hidden;
  max-height: calc(8 * var(--space-24));
}

.editing {
  display: grid;
  gap: var(--space-8);
}
</style>
