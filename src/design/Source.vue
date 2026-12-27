<script setup>
// The text of a result with line numbers, ready to be changed.
import { computed, nextTick, ref, useTemplateRef } from 'vue'

const text = defineModel({ type: String, required: true })
defineProps({ label: { type: String, required: true } })
const emit = defineEmits(['save'])
const area = useTemplateRef('area')
const top = ref(0)
const LINE = 20

const numbers = computed(() => Array.from({ length: text.value.split('\n').length }, (_, n) => n + 1).join('\n'))

/** Marks a line and brings it into the middle. */
async function goTo(line) {
  await nextTick()
  const start = text.value.split('\n').slice(0, line - 1).join('\n').length + (line > 1 ? 1 : 0)
  const end = text.value.indexOf('\n', start)
  area.value.focus()
  area.value.setSelectionRange(start, end < 0 ? text.value.length : end)
  area.value.scrollTop = (line - 1) * LINE - area.value.clientHeight / 2
  area.value.scrollLeft = 0
}
defineExpose({ goTo })
</script>

<template>
  <div class="source">
    <div class="numbers" aria-hidden="true"><pre :style="{ transform: `translateY(${-top}px)` }">{{ numbers }}</pre></div>
    <textarea ref="area" v-model="text" :aria-label="label" spellcheck="false" autocapitalize="off" wrap="off" @scroll="top = area.scrollTop" @keydown.ctrl.s.prevent="emit('save')" />
  </div>
</template>

<style scoped>
.source {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  height: 100%;
  min-height: 0;
  background: var(--color-canvas);
}

.numbers {
  overflow: hidden;
  padding: var(--space-8);
  color: var(--color-text-muted);
  text-align: end;
  user-select: none;
}

textarea {
  width: 100%;
  height: 100%;
  padding: var(--space-8) var(--space-12);
  border: 0;
  background: transparent;
  font: var(--text-code);
  tab-size: 2;
  resize: none;
}

textarea:focus-visible {
  outline-offset: -2px;
}
</style>
