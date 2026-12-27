<script setup>
// The full text of a step. With `diff`, lines that start with + or - are coloured.
import { computed } from 'vue'

const props = defineProps({ text: { type: String, required: true }, diff: Boolean })
const kinds = { '+': 'added', '-': 'removed' }
const lines = computed(() => props.text.split('\n').map((text) => ({ text, kind: kinds[text[0]] })))
</script>

<template>
  <pre v-if="diff" tabindex="0"><span v-for="(line, n) in lines" :key="n" :class="line.kind">{{ line.text }}
</span></pre>
  <pre v-else tabindex="0">{{ text }}</pre>
</template>

<style scoped>
pre {
  overflow: auto;
  max-height: 320px;
  padding: var(--space-8) var(--space-12);
  border-radius: var(--radius-4);
  background: var(--color-inset);
  tab-size: 4;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

pre:focus-visible {
  outline-offset: -2px;
}

span {
  display: block;
  margin: 0 calc(-1 * var(--space-12));
  padding: 0 var(--space-12);
}

.added {
  background: var(--color-diff-add);
}

.removed {
  background: var(--color-diff-remove);
}
</style>
