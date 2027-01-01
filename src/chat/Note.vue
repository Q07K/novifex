<script setup>
// Something the app did in this chat, on one line. If there is a text, it opens.
import { Ban, BellRing, ChevronRight, FileWarning, ImageOff, OctagonX, CornerDownRight, Scissors } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { fromEngine } from '../engine-words.js'
import Detail from './Detail.vue'
import { rulesCut, t } from './texts.js'

const props = defineProps({ row: { type: Object, required: true } })
const chat = inject('chat')
const icons = { reminded: BellRing, cleared: Scissors, summed: Scissors, hidden: ImageOff, rules_cut: FileWarning, continued: CornerDownRight, failed: OctagonX, barred: Ban }
/** A failure that was followed by something is only history. */
const what = computed(() => props.row.what ?? props.row.kind)
const open = computed(() => chat.opened.has(props.row.key))
</script>

<template>
  <div class="note">
    <component :is="row.text ? 'button' : 'p'" class="line muted caption" :type="row.text ? 'button' : null" :aria-expanded="row.text ? open : null" @click="row.text && chat.toggle(row.key)">
      <component :is="icons[what]" :size="16" aria-hidden="true" />
      <span>{{ what === 'rules_cut' ? rulesCut(row.values) : t(what === 'failed' ? 'failedOnce' : what, row.values) }}</span>
      <ChevronRight v-if="row.text" class="chevron" :class="{ open }" :size="16" aria-hidden="true" />
    </component>
    <Detail v-if="open" :text="['failed', 'barred'].includes(what) ? fromEngine(row.text) : row.text" />
  </div>
</template>

<style scoped>
.note {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-small);
  padding: 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  background: transparent;
  text-align: start;
}

.line:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.line > svg {
  flex: none;
}

button.line:hover {
  background: var(--color-hover);
}

.chevron {
  transition: rotate var(--duration-fast) var(--ease-out);
}

.open {
  rotate: 90deg;
}
</style>
