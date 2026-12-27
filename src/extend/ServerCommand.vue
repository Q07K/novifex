<script setup>
// What starting a server really runs, in full. Variables count too, because they can change what a program does.
import { words } from '../words.js'
import { joinLine } from './mcp-text.js'

defineProps({ server: { type: Object, required: true } })
const t = words({ en: { with: 'with', saved: '(saved)' }, ko: { with: '함께 넘기는 값', saved: '(저장한 값)' } })
</script>

<template>
  <pre tabindex="0">{{ server.url ?? joinLine([server.command, ...(server.args ?? [])]) }}<template v-for="(value, name) in server.env ?? server.headers" :key="name">
<span class="muted">{{ t('with') }}</span> {{ name }}={{ value === '(saved)' ? t('saved') : value }}</template></pre>
</template>

<style scoped>
pre {
  max-height: 240px;
  padding: var(--space-8) var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
