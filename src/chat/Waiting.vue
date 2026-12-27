<script setup>
// The messages of a chat that are not sent yet.
import { Undo2 } from '../ui/icons.js'
import { computed } from 'vue'
import { ask } from '../engine.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { t as tp } from './pictures.js'
import { withoutBeside } from './beside.js'
import { fromText } from './said.js'
import { isWorking } from './status.js'
import { t } from './texts.js'

const props = defineProps({
  view: { type: Object, required: true },
  /** Gets a message that was taken back: Queued of wire/src/chat.rs. No event, because this list is gone before the last one is back. */
  back: { type: Function, required: true },
})
const working = computed(() => isWorking(props.view.card))
const act = (name, values) => ask('chat', name, { chat: props.view.card.id, ...values })

// An empty message sends only these. "continue" would first go on with what the person has stopped.
const send = () => attempt(() => act('send', { text: '', seen: props.view.lines }))
/** What the person wrote, without the text of the things they point at. */
function wordsOf(message) {
  const { text, pieces } = fromText(message.text)
  return [text, ...withoutBeside(pieces).map(({ title, note }) => (note ? `${title}: ${note}` : title))].filter(Boolean).join(' · ')
}
const takeBack = (message) => attempt(async () => {
  await act('unsend', { place: message.place })
  props.back(message)
})
</script>

<template>
  <ul>
    <li v-if="!working && view.card.state !== 'elsewhere'">
      <span class="clip caption muted">{{ t('notSent') }}</span>
      <Button size="small" @click="send">{{ t('send') }}</Button>
    </li>
    <li v-for="waiting in view.queue" :key="waiting.place">
      <span v-if="working" class="caption muted">{{ t(waiting.when === 'now' ? 'waitsNow' : 'waitsAfter') }}</span>
      <span class="clip" :title="wordsOf(waiting)">{{ wordsOf(waiting) }}</span>
      <span v-if="waiting.pictures" class="caption muted">{{ tp('count', { count: waiting.pictures.length }) }}</span>
      <Button kind="quiet" size="small" :icon="Undo2" @click="takeBack(waiting)">{{ t('takeBack') }}</Button>
    </li>
  </ul>
</template>

<style scoped>
ul {
  max-height: 104px;
  padding: 0;
  overflow: auto;
  border: 0;
  outline: var(--border-thin) dashed var(--color-border-control);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  list-style: none;
}

li {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-4) var(--space-4) var(--space-4) var(--space-12);
}

li > :first-child {
  flex: none;
}

li > .clip {
  flex: 1;
}
</style>
