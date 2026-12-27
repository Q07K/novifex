<script setup>
// The bar that looks for a word in what a terminal shows. The newest output is at the bottom, so Enter goes up.
import { ChevronDown, ChevronUp, X } from '../ui/icons.js'
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { marksNow } from './colours.js'

const props = defineProps({
  /** The search addon of xterm. */
  search: { type: Object, required: true },
})
const emit = defineEmits(['close'])

const t = words({
  en: { find: 'Find in the terminal', up: 'Further up (Enter)', down: 'Further down (Shift+Enter)', close: 'Close (Esc)', none: 'Not found', of: '{n} of {of}', many: '{of} found' },
  ko: { find: '터미널에서 찾기', up: '위로 찾기 (Enter)', down: '아래로 찾기 (Shift+Enter)', close: '닫기 (Esc)', none: '찾는 글자가 없습니다', of: '{of}개 중 {n}번째', many: '{of}개 찾음' },
})

const field = useTemplateRef('field')
const wanted = ref('')
const found = ref(null)
const look = (up, incremental = false) => props.search[up ? 'findPrevious' : 'findNext'](wanted.value, { incremental, decorations: marksNow() })
watch(wanted, (text) => {
  if (text) return look(true, true)
  props.search.clearDecorations()
  found.value = null
})

let deaf
onMounted(() => {
  deaf = props.search.onDidChangeResults(({ resultIndex: n, resultCount: of }) => (found.value = wanted.value ? { n: n + 1, of } : null))
  field.value.focus()
})
onBeforeUnmount(() => {
  deaf.dispose()
  props.search.clearDecorations()
})
defineExpose({ focus: () => field.value.select() })
</script>

<template>
  <div class="find" role="search" @keydown.esc.prevent="emit('close')">
    <input ref="field" v-model="wanted" class="input" type="text" spellcheck="false" :aria-label="t('find')" :placeholder="t('find')" @keydown.enter.prevent="$event.isComposing || (wanted && look(!$event.shiftKey))" />
    <span class="caption muted numbers" role="status">{{ found ? t(!found.of ? 'none' : found.n ? 'of' : 'many', found) : '' }}</span>
    <Button kind="quiet" :icon="ChevronUp" :label="t('up')" :disabled="!wanted" @click="look(true)" />
    <Button kind="quiet" :icon="ChevronDown" :label="t('down')" :disabled="!wanted" @click="look(false)" />
    <Button kind="quiet" :icon="X" :label="t('close')" @click="emit('close')" />
  </div>
</template>

<style scoped>
.find {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-8) var(--space-16);
  border-bottom: var(--border-thin) solid var(--color-border);
}

.input {
  flex: 1;
  min-width: 0;
  max-width: 320px;
  margin-inline-end: var(--space-4);
}

[role='status'] {
  margin-inline-end: auto;
  white-space: nowrap;
}
</style>
