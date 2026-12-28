<script setup>
// What a check found: Finding[] of wire/src/model.rs. The slot is a last line, for example what is going on now.
import { CircleCheck, OctagonX, TriangleAlert } from '../ui/icons.js'
import { language, words } from '../words.js'
import { say } from './findings.js'
import Marked from './Marked.vue'

defineProps({ findings: { type: Array, required: true } })
const icons = { good: CircleCheck, warning: TriangleAlert, bad: OctagonX }
const t = words({
  en: { good: 'Good', warning: 'Could be better', bad: 'Problem', fix: 'What to do' },
  ko: { good: '좋음', warning: '아쉬움', bad: '문제', fix: '할 일' },
})
</script>

<template>
  <ul class="findings">
    <li v-for="finding in findings.map((f) => ({ level: f.level, ...say(f, language) }))" :key="finding.title + finding.text" :class="finding.level">
      <component :is="icons[finding.level]" :size="16" role="img" :aria-label="t(finding.level)" />
      <div>
        <h3>{{ finding.title }}</h3>
        <p>{{ finding.text }}</p>
        <p v-if="finding.fix" class="fix"><strong>{{ t('fix') }}</strong> <Marked :text="finding.fix" /></p>
      </div>
    </li>
    <slot />
  </ul>
</template>

<style scoped>
.findings {
  display: grid;
  gap: var(--space-12);
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr);
  gap: var(--space-8);
}

li > svg {
  margin-top: var(--space-2);
}

p {
  color: var(--color-text-muted);
  overflow-wrap: anywhere;
}

.good > svg {
  color: var(--color-success);
}

.warning > svg {
  color: var(--color-warning-mark);
}

.bad > svg {
  color: var(--color-danger-mark);
}

.warning p,
.bad p {
  color: var(--color-text);
}

.fix {
  margin-top: var(--space-4);
  line-height: 24px;
}

strong {
  margin-inline-end: var(--space-4);
  font-weight: var(--weight-semibold);
}
</style>
