<script setup>
// What goes on beside the answer: handed-over work and the task list, behind one button at the top.
import { computed, useId } from 'vue'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { phase } from './helpers.js'
import Helpers from './Helpers.vue'
import Tasks from './Tasks.vue'

const props = defineProps({ chat: { type: String, required: true }, todo: { type: Array, required: true } })
const emit = defineEmits(['report'])
const t = words({ en: { activity: 'Activity' }, ko: { activity: '활동' } })
const id = useId()
const helpers = computed(() => Object.values(state.cards).filter((card) => card.kind === 'agent' && card.parent === props.chat))
const going = computed(() => helpers.value.filter((card) => ['working', 'asking'].includes(phase(card))).length + props.todo.filter((task) => task.state === 'open').length)
</script>

<template>
  <template v-if="helpers.length || todo.length">
    <Button class="activity" kind="quiet" :popovertarget="id" :style="`anchor-name: --${id}`">{{ t('activity') }}<span v-if="going" class="numbers muted">{{ going }}</span></Button>
    <div :id="id" popover class="activity-panel" :aria-label="t('activity')" :style="`position-anchor: --${id}`">
      <Helpers :chat="chat" expanded @report="(piece) => emit('report', piece)" />
      <Tasks v-if="todo.length" :todo="todo" expanded />
    </div>
  </template>
</template>

<style scoped>
.activity-panel {
  position-area: bottom span-left;
  width: 360px;
  /* The lists in it do not scroll by themselves, so that there is one bar for all. */
  max-height: min(60vh, 100% - var(--space-8));
  margin: var(--space-4) 0;
  padding: var(--space-8);
  overflow: auto;
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
  color: inherit;
  box-shadow: var(--shadow-overlay);
}

.activity-panel:popover-open {
  display: grid;
  gap: var(--space-12);
}
</style>
