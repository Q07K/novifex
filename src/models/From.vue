<script setup>
// Where a value comes from: "default", "person", "project" or "locked".
import { Lock } from '../ui/icons.js'
import Badge from '../ui/Badge.vue'
import { words } from '../words.js'

defineProps({ from: { type: String, required: true } })
const tones = { default: 'plain', person: 'plain', project: 'plain', locked: 'warning' }
const t = words({
  en: { default: 'Default', person: 'Set by you', project: 'Set by the project', locked: 'Restricted by the project' },
  ko: { default: '기본값', person: '내가 정함', project: '프로젝트가 정함', locked: '프로젝트가 제한함' },
})
</script>

<template>
  <Badge :tone="tones[from]" :icon="from === 'locked' ? Lock : null">{{ t(from) }}</Badge>
</template>
