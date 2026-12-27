<script setup>
// The card with the whole name of a tab, and with what goes on in it. The tab itself says all of this to a screen reader.
// It is a popover, because the page of a browser pane is a window over ours, and makes room only for one, see browser/follow.js.
import { computed, useTemplateRef, watch } from 'vue'
import { card } from './card.js'
import { faceOf } from './face.js'
import { tabOf } from './layout.js'

const box = useTemplateRef('box')
const face = computed(() => {
  const tab = tabOf(card.id)
  return tab && faceOf(tab)
})
watch(() => Boolean(face.value), (now) => (now ? box.value.showPopover() : box.value.hidePopover()), { flush: 'post' })
</script>

<template>
  <div ref="box" popover="manual" aria-hidden="true" :style="{ ...face?.tint, top: `${card.y + 8}px`, left: `${card.x}px`, transform: `translateX(min(0px, 100vw - ${card.x + 16}px - 100%))` }">
    <template v-if="face">
      <div><span v-if="face.project" class="of">{{ `${face.project} / ` }}</span>{{ face.title }}</div>
      <div v-if="face.whose || face.news" class="muted caption">{{ [face.whose, face.news].filter(Boolean).join(' · ') }}</div>
    </template>
  </div>
</template>

<style scoped>
/* With one line of each, it ends where the bar of a page does, so the page of a browser pane does not have to make room. */
[popover] {
  position: fixed;
  inset: auto;
  align-content: center;
  width: max-content;
  max-width: 320px;
  min-height: 32px;
  margin: 0;
  padding: var(--space-4) var(--space-12);
  overflow: visible;
  border: 0;
  --line: var(--color-border);
  border-radius: var(--radius-8);
  background: var(--color-raised);
  color: var(--color-text);
  box-shadow: var(--shadow-overlay);
  overflow-wrap: anywhere;
  pointer-events: none;
}

[popover]:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.of {
  color: var(--tint-ink);
}
</style>
