<script setup>
// The button that shows and hides the list. All of the space around it can be pressed, up to the corner of the window. In a narrow
// window the list lies over the tabs, and there it has the same button in the same place.
import { PanelLeft } from '../ui/icons.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { waiting } from './attention.js'
import { listOpen } from './layout.js'

const t = words({
  en: { list: 'Show the list (Ctrl+B)', hide: 'Hide the list (Ctrl+B)', wait: '{n} waiting for you' },
  ko: { list: '목록 보이기 (Ctrl+B)', hide: '목록 숨기기 (Ctrl+B)', wait: '{n}개가 나를 기다림' },
})
</script>

<template>
  <!-- With the mouse, the keyboard stays where the person writes. -->
  <div class="corner" :class="{ waits: !listOpen && waiting.length }" @mousedown.prevent @click="listOpen = !listOpen">
    <Button class="fold" :icon="PanelLeft" :aria-expanded="listOpen" :label="[t(listOpen ? 'hide' : 'list'), !listOpen && waiting.length && t('wait', { n: waiting.length })].filter(Boolean).join('\n')" />
    <span v-if="!listOpen && waiting.length" class="caption numbers" aria-hidden="true">{{ waiting.length }}</span>
  </div>
</template>

<style scoped>
/* The row of tabs begins under its right end, see TabBar.vue. */
.corner {
  position: relative;
  z-index: 1;
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  padding: 0 var(--space-6);
}

.waits {
  padding-inline-end: var(--space-12);
}

.fold {
  width: 28px;
  height: 28px;
  --line: var(--color-border);
  background: var(--color-canvas);
}

.corner:hover .fold {
  background: var(--color-active);
}
</style>
