<script setup>
// What the checks say about a page, and what went wrong while it was running.
import { CircleCheck, Info, OctagonX } from '../ui/icons.js'
import { fromEngine } from '../engine-words.js'
import { piece } from '../pieces.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import { findingLine } from './describe.js'
import { problemOf, t } from './texts.js'

const props = defineProps({
  /** {level, rule, line, text} as in wire/src/design.rs. */
  findings: { type: Array, required: true },
  /** False if this kind of result is not checked. */
  checked: Boolean,
  from: { type: String, required: true },
})
const emit = defineEmits(['add', 'line'])

// The agent gets the words of the engine, and only the list here is in the language of the person.
// An error in the page is said by the page, not by the engine.
const titles = ['contrast', 'alt', 'label', 'touch', 'width', 'focus', 'states', 'small', 'inPage']
function add(some) {
  const text = some.map((f) => `- ${findingLine(f)}`).join('\n')
  // The person asked for all of them, so they are not shortened as other pieces are.
  emit('add', { ...piece({ kind: 'error', title: some.length > 1 ? t('findings') : title(some[0]), from: props.from, note: t('pleaseFix') }), text })
}
const title = ({ level, rule }) => (titles.includes(rule) ? t(rule) : t(level))
</script>

<template>
  <div class="findings">
    <template v-if="!findings.length">
      <h3 class="fine"><CircleCheck v-if="checked" :size="16" aria-hidden="true" />{{ checked ? t('fine') : t('noCheck') }}</h3>
      <p v-if="checked" class="muted">{{ t('fineText') }}</p>
    </template>
    <Button v-if="findings.length > 1" @click="add(findings)">{{ t('fixAll') }}</Button>
    <ul>
      <li v-for="(finding, n) in findings" :key="n">
        <div class="head">
          <Badge :tone="finding.level === 'error' ? 'danger' : 'info'" :icon="finding.level === 'error' ? OctagonX : Info">{{ title(finding) }}</Badge>
          <Button v-if="finding.line" size="small" kind="quiet" @click="emit('line', finding.line)">{{ t('line', { n: finding.line }) }}</Button>
        </div>
        <p>{{ finding.rule === 'inPage' ? problemOf(finding.text) : fromEngine(finding.text) }}</p>
        <Button size="small" @click="add([finding])">{{ t('fix') }}</Button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.findings,
li {
  display: grid;
  gap: var(--space-8);
  grid-template-columns: minmax(0, 1fr);
  justify-items: start;
}

.fine {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.fine svg {
  color: var(--color-success);
}

ul {
  width: 100%;
  padding: 0;
  list-style: none;
}

li {
  padding: var(--space-12) 0;
  overflow-wrap: anywhere;
}

li + li {
  border-top: var(--border-thin) solid var(--color-border);
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}
</style>
