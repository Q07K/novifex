<script setup>
// The buttons of the window. They only show what frame.rs says, because something of Windows lies over them and gets the
// mouse. A click comes here from a screen reader.
import { computed } from 'vue'
import { windowDo } from '../host.js'
import { words } from '../words.js'
import { frame } from './frame.js'
import { BUTTONS, RESTORE } from './window-marks.js'

const t = words({
  en: { window: 'Window', minimize: 'Minimize', maximize: 'Maximize', restore: 'Restore', close: 'Close' },
  ko: { window: '창', minimize: '최소화', maximize: '최대화', restore: '이전 크기로', close: '창 닫기' },
})
const all = computed(() => BUTTONS.map(({ act, path }) => (act === 'maximize' && frame.maximized ? { act, name: t('restore'), path: RESTORE } : { act, name: t(act), path })))
</script>

<template>
  <div class="window" role="group" :aria-label="t('window')">
    <button v-for="({ act, name, path }, n) in all" :key="act" type="button" tabindex="-1" :class="[act, { over: frame.over === n, down: frame.down === n && frame.over === n }]" :aria-label="name" @click="windowDo(act)">
      <!-- A 10px mark in the 16px that every other icon has. -->
      <svg viewBox="-3 -3 16 16" width="16" height="16" aria-hidden="true"><path :d="path" /></svg>
    </button>
  </div>
</template>

<style scoped>
/* The sizes are those that Windows gives its own buttons, in the row of tabs. The same as in frame.rs. */
.window {
  position: fixed;
  inset: 0 0 auto auto;
  z-index: 4;
  display: flex;
}

button {
  display: grid;
  place-items: center;
  width: 48px;
  height: 40px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--color-text);
}

.over {
  background: var(--color-hover);
}

.down {
  background: var(--color-active);
}

.close.over {
  background: var(--color-danger-solid);
  color: var(--color-on-danger);
}

.close.down {
  background: var(--color-danger-solid-active);
}

/* A contrast theme of Windows takes away every ground of a button. */
@media (forced-colors: active) {
  .over {
    outline: var(--border-thick) solid Highlight;
    outline-offset: -2px;
  }

  .down {
    outline-width: 4px;
    outline-offset: -4px;
  }
}

path {
  fill: none;
  stroke: currentColor;
}
</style>
