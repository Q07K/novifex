<script setup>
// What is not saved yet, always in sight: the changes made by pointing, each with a way back, and one button to save all.
import { Undo2 } from '../ui/icons.js'
import Button from '../ui/Button.vue'
import { FIELDS } from './edits.js'
import { t } from './texts.js'

defineProps({
  /** As in edits.js. */
  changes: { type: Array, required: true },
  /** The number the saved version gets. */
  next: { type: Number, required: true },
  busy: Boolean,
})
const emit = defineEmits(['back', 'discard', 'save'])
const short = (selector) => selector.split(' > ').at(-1)
</script>

<template>
  <footer>
    <ul v-if="changes.length" :aria-label="t('open')">
      <li v-for="(one, n) in changes" :key="`${one.mark} ${one.name}`">
        <code class="clip" :title="one.selector">{{ short(one.selector) }}</code>
        <span class="clip" :title="one.value">{{ t(FIELDS[one.name]) }}: {{ one.value }}</span>
        <Button size="small" kind="quiet" :icon="Undo2" @click="emit('back', n)">{{ t('takeBack') }}</Button>
      </li>
    </ul>
    <div class="line">
      <span class="muted">{{ changes.length ? t('openChanges', { n: changes.length }) : t('unsaved') }}</span>
      <Button kind="quiet" @click="emit('discard')">{{ t(changes.length > 1 ? 'allBack' : 'discard') }}</Button>
      <Button kind="primary" :busy="busy" @click="emit('save')">{{ t('saveVersion', { n: next }) }}</Button>
    </div>
  </footer>
</template>

<style scoped>
footer {
  border-top: var(--border-thin) solid var(--color-border);
  background: var(--color-canvas);
}

/* Four of them, and a part of the fifth, so that it can be seen that there are more. */
ul {
  max-height: 144px;
  padding: var(--space-4) var(--space-12);
  overflow: auto;
}

li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) auto;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-medium);
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-8) var(--space-12);
}

.line > span {
  flex: 1;
}
</style>
