<script setup>
// A field with one of several values. Use it like <select>:
// <Select v-model="value" :id="id"><option value="a">First</option></Select>
// The field is drawn here, because every engine draws its own. The list that opens is the one of the system.
import { useTemplateRef } from 'vue'
import { ChevronDown } from './icons.js'

defineOptions({ inheritAttrs: false })
const value = defineModel({ type: null })
const field = useTemplateRef('field')
defineExpose({ focus: () => field.value.focus() })
</script>

<template>
  <span class="select" :class="$attrs.class">
    <select v-bind="{ ...$attrs, class: 'input' }" ref="field" v-model="value"><slot /></select>
    <ChevronDown :size="16" aria-hidden="true" />
  </span>
</template>

<style scoped>
/* `--side` is the space at both ends. */
.select {
  position: relative;
  display: grid;
  align-items: center;
  width: 100%;
  min-width: 0;
}

.input {
  min-width: 0;
  padding: 0 calc(var(--side, var(--space-12)) + 16px + var(--space-8)) 0 var(--side, var(--space-12));
  overflow: hidden;
  appearance: none;
  text-overflow: ellipsis;
  white-space: nowrap;
}

svg {
  position: absolute;
  inset-inline-end: var(--side, var(--space-12));
  color: var(--color-text-muted);
  pointer-events: none;
}

.input:disabled + svg {
  color: var(--color-text-disabled);
}
</style>
