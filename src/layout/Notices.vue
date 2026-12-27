<script setup>
// Messages that belong to no pane. They lie over the upper corner, below the two rows of buttons of a pane, so that they move nothing. A chat
// has its newest words and the questions that its work waits for at the other end. A page of the browser is drawn over ours and stands still while something of ours is in front of
// it, so next to one they get a place of their own.
import { X } from '../ui/icons.js'
import { computed } from 'vue'
import { dropNotice, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { seen, tabOf } from './layout.js'
import { grouped, shownOf } from './notices.js'

/** An "undo" is done, too, but it stays: its button is the only way back. */
const TONES = { problem: 'warning', question: 'info', done: 'plain', undo: 'plain', hint: 'hint' }
const t = words({ en: { close: 'Close the message', all: 'Close all ({n})', problem: 'Problem', question: 'Something to do', done: 'Done', undo: 'Done', hint: 'Hint' }, ko: { close: '알림 닫기', all: '모두 닫기 ({n})', problem: '문제', question: '할 일', done: '완료', undo: '완료', hint: '알림' } })

const groups = computed(() => grouped(state.notices))
const shut = (ids) => ids.forEach(dropNotice)
const beside = computed(() => [...seen.value.keys()].some((id) => tabOf(id)?.at.pane === 'browser'))
</script>

<template>
  <div class="notices" :class="{ beside }" aria-live="polite">
    <Button v-if="groups.length > 1" class="all" size="small" @click="shut(state.notices.map(({ id }) => id))">{{ t('all', { n: state.notices.length }) }}</Button>
    <Banner v-for="{ key, text, kind, act, ids } in shownOf(groups)" :key="key" :tone="TONES[kind]" :text="text">
      <span class="unseen">{{ t(kind) }}</span>
      <span v-if="ids.length > 1" class="caption numbers">×{{ ids.length }}</span>
      <Button v-if="act" class="act" kind="quiet" @click="shut(ids), act.run()">{{ act.label }}</Button>
      <Button class="muted" kind="quiet" :icon="X" :label="t('close')" @click="shut(ids)" />
    </Banner>
  </div>
</template>

<style scoped>
/* Around the messages there is room for their shadows. Nothing but the messages takes the mouse. */
.notices {
  position: fixed;
  right: 0;
  top: 128px;
  z-index: 3;
  display: grid;
  gap: var(--space-8);
  width: min(calc(360px + 2 * var(--space-16)), 100vw);
  max-height: 40%;
  padding: var(--space-8) var(--space-16) var(--space-16);
  overflow: auto;
  pointer-events: none;
}

.notices > * {
  pointer-events: auto;
}

.notices > :deep(.banner) {
  padding: var(--space-4) var(--space-4) var(--space-4) var(--space-12);
  --line: var(--color-border);
  box-shadow: var(--shadow-overlay);
}

.notices > :deep(:is(.plain, .hint)) {
  background: var(--color-raised);
}

/* What is done says so in its words. */
.notices > :deep(.plain > svg) {
  display: none;
}

.act {
  color: var(--color-accent);
}

.beside {
  position: static;
  flex: none;
  justify-self: end;
  align-self: end;
}

.beside:empty {
  padding: 0;
}

.all {
  justify-self: end;
}
</style>
