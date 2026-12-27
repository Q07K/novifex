<script setup>
// The bar for finding words in the file that is open.
import { ChevronDown, ChevronUp, X } from '../ui/icons.js'
import { onMounted, useTemplateRef } from 'vue'
import Button from '../ui/Button.vue'
import { t } from './texts.js'

/** `place` is the number of the hit the person is at, from 0, and `more` says that they are not all counted. */
defineProps({ count: { type: Number, required: true }, place: { type: Number, required: true }, more: Boolean })
const words = defineModel({ type: String, required: true })
const emit = defineEmits(['step', 'close'])
const field = useTemplateRef('field')
const focus = () => field.value.select()
onMounted(focus)
defineExpose({ focus })

function key(event) {
  if (event.isComposing) return
  if (event.key === 'Enter') emit('step', event.shiftKey ? -1 : 1)
  else if (event.key === 'Escape') emit('close')
  else return
  event.preventDefault()
  event.stopPropagation()
}
</script>

<template>
  <div class="find" role="search" @keydown="key">
    <!-- v-model would wait until a Korean letter is finished. -->
    <input ref="field" class="input" type="text" spellcheck="false" :value="words" :aria-label="t('findText')" :placeholder="t('findText')" @input="words = $event.target.value" />
    <span class="caption muted numbers count" role="status">{{ !words ? '' : count ? t('count', { n: place + 1, all: `${count.toLocaleString()}${more ? '+' : ''}` }) : t('none') }}</span>
    <Button kind="quiet" size="small" :icon="ChevronUp" :label="t('previous')" :disabled="!count" @click="emit('step', -1)" />
    <Button kind="quiet" size="small" :icon="ChevronDown" :label="t('next')" :disabled="!count" @click="emit('step', 1)" />
    <Button kind="quiet" size="small" :icon="X" :label="t('close')" @click="emit('close')" />
  </div>
</template>

<style scoped>
.find {
  position: absolute;
  inset-block-start: var(--space-8);
  inset-inline-end: var(--space-24);
  z-index: 2;
  display: flex;
  align-items: center;
  gap: var(--space-4);
  max-width: calc(100% - var(--space-32));
  padding: var(--space-4);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
  box-shadow: var(--shadow-overlay);
}

.input {
  flex: 1 1 200px;
  min-width: 80px;
}

.count {
  flex: none;
  min-width: 72px;
  text-align: center;
}
</style>
