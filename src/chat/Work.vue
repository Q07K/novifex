<script setup>
// Thoughts and tool calls in a row. More than one become a single line that opens. While the chat works, the one at work
// or the newest stays visible below it.
import { ChevronRight, ListChecks } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { count } from './rows.js'
import { isInWork } from './status.js'
import Step from './Step.vue'
import { t } from './texts.js'

const props = defineProps({
  row: { type: Object, required: true },
  live: Boolean,
  /** The part that is at work. */
  busy: { type: Object, default: null },
})
const chat = inject('chat')
const open = computed(() => chat.opened.has(props.row.key))
const shown = computed(() => (open.value || props.row.parts.length === 1 ? props.row.parts : props.live ? [props.busy ?? props.row.parts.at(-1)] : []))

const summary = computed(() => {
  const all = count(props.row.parts, isInWork(chat.view.value.card))
  const said = ['looked', 'changed', 'ran', 'used'].filter((what) => all[what]).map((what) => t(all[what] === 1 ? `${what}1` : what, { count: all[what] }))
  if (all.planned && !said.length) said.push(t('planned'))
  if (all.failed) said.push(t('failedCount', { count: all.failed }))
  if (all.denied) said.push(t('deniedCount', { count: all.denied }))
  if (all.halfway) said.push(t('halfwayCount', { count: all.halfway }))
  const text = said.join(' · ') || t(props.live ? 'working' : 'thought')
  return text[0].toUpperCase() + text.slice(1)
})
</script>

<template>
  <div class="work">
    <button v-if="row.parts.length > 1" type="button" class="row" :aria-expanded="open" @click="chat.toggle(row.key)">
      <ListChecks :size="16" aria-hidden="true" />
      <span class="clip">{{ summary }}</span>
      <ChevronRight class="chevron" :class="{ open }" :size="16" aria-hidden="true" />
    </button>
    <div v-if="shown.length" :class="{ inner: row.parts.length > 1 }"><Step v-for="part in shown" :key="part.key" :part="part" :busy="part === busy" /></div>
  </div>
</template>

<style scoped>
.work {
  min-width: 0;
}

.row > svg {
  flex: none;
}

.chevron {
  margin-inline-start: auto;
  color: var(--color-text-muted);
  transition: rotate var(--duration-fast) var(--ease-out);
}

.open {
  rotate: 90deg;
}

.inner {
  padding-inline-start: var(--space-24);
}
</style>
