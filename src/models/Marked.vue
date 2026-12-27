<script setup>
// A text in which `commands` between backticks look like code.
import { parts } from './findings.js'

defineProps({ text: { type: String, required: true } })
</script>

<template>
  <span><template v-for="(part, n) in parts(text)" :key="n"><code v-if="part.code">{{ part.code }}</code><template v-else>{{ part.text }}</template></template></span>
</template>

<style scoped>
code {
  padding: 0 var(--space-4);
  border-radius: var(--radius-4);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  user-select: all;
}
</style>
