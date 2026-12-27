<script setup>
// Says that a folder is a copy of its project, where nothing else on the page does. For the project itself it is not there.
import { words } from '../words.js'
import { isCopy, nameOf } from './projects.js'

defineProps({ folder: { type: String, required: true } })
const t = words({ en: { copy: 'Copy', of: 'Copy of {name}' }, ko: { copy: '워크트리', of: '{name}의 워크트리' } })
</script>

<template>
  <span v-if="isCopy(folder)" class="copy" :title="`${t('of', { name: nameOf(folder) })}\n${folder}`">{{ t('copy') }}</span>
</template>

<style scoped>
.copy {
  flex: none;
  font: var(--text-caption);
  font-weight: var(--weight-medium);
}
</style>
