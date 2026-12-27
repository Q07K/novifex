<script setup>
// Under a page while the person points at things in it. It has one height, so that the page stays where it is.
import { ArrowUp, List, MessageCirclePlus, X } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import Menu from '../ui/Menu.vue'
import { chatFor, sendBox, waitingIn } from './sent.js'
import { t } from './words.js'

const props = defineProps({
  board: { type: Object, required: true },
  /** Something that was picked is not in the page any more. */
  lost: Boolean,
  own: { type: String, default: '' },
  folder: { type: String, default: '' },
})
/** "open" has the id of a comment, for whoever cannot press its pin. */
const emit = defineEmits(['stop', 'open'])
const chat = computed(() => chatFor(props.own, props.folder) ?? '')
const waiting = computed(() => waitingIn(chat.value))
const message = computed(() => {
  if (props.lost) return t(props.board.note.trim() ? 'lostKept' : 'lost')
  return waiting.value ? t('collected', { n: waiting.value }) : props.board.told || t('pageTip')
})
const all = computed(() => props.board.threads.map(({ id, n, name }) => ({ label: `${n}. ${name}`, run: () => emit('open', id) })))
const busy = ref(false)
async function send() {
  busy.value = true
  const to = chat.value
  await attempt(async () => {
    props.board.told = await sendBox(to, props.folder)
  })
  busy.value = false
}
</script>

<template>
  <div class="bar">
    <MessageCirclePlus :size="16" aria-hidden="true" />
    <p class="clip" role="status" :title="message">{{ message }}</p>
    <Menu v-if="all.length" size="small" :label="t('allComments')" :icon="List" :items="all" />
    <Button v-if="waiting" size="small" kind="primary" :icon="ArrowUp" :title="t('sendAllAbout')" :busy="busy" @click="send">{{ t('sendAll', { n: waiting }) }}</Button>
    <Button size="small" kind="quiet" :icon="X" :label="t('endPicking')" @click="emit('stop')" />
  </div>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  height: var(--control-large);
  padding: 0 var(--space-12);
  box-shadow: inset 0 var(--border-thin) 0 var(--color-border);
}

@media (forced-colors: active) {
  .bar {
    border-top: var(--border-thin) solid;
  }
}

svg {
  flex: none;
  color: var(--color-accent);
}

p {
  flex: 1;
}
</style>
