<script setup>
// How full the context is, as a ring and in words. Behind it is the short view of what fills it.
import { computed, ref, useId, useTemplateRef } from 'vue'
import { partOf } from '../context/parts.js'
import Short from '../context/Short.vue'
import { short, t } from '../context/texts.js'

const props = defineProps({ view: { type: Object, required: true } })
const id = useId()
/** null while nobody knows it: the engine learns it with the first reply. */
const part = computed(() => partOf(props.view.meter))
/** From here on, older messages are summed up. Other agent programs have rules of their own. */
const full = computed(() => (props.view.meter.sums_at ? partOf({ ...props.view.meter, used: props.view.meter.sums_at }) : 85))
const words = computed(() => {
  if (part.value !== null) return t('part', { part: part.value })
  return props.view.meter.used ? t('only', { used: short(props.view.meter.used) }) : t('title')
})
const shown = ref(false)
const panel = useTemplateRef('panel')
</script>

<template>
  <button type="button" class="meter caption" :class="{ high: part >= full }" :popovertarget="id" :aria-label="words" :title="words" :style="`anchor-name: --${id}`">
    <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <circle cx="8" cy="8" r="6.67" />
      <circle v-if="part" class="used" cx="8" cy="8" r="6.67" pathLength="100" :stroke-dasharray="`${part} 100`" />
    </svg>
  </button>
  <div :id="id" ref="panel" popover :aria-label="t('title')" :style="`position-anchor: --${id}`" @toggle="shown = $event.newState === 'open'">
    <Short v-if="shown" :view="view" @leave="panel.hidePopover()" />
  </div>
</template>

<style scoped>
.meter {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  height: var(--control-small);
  padding: 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  background: transparent;
  color: var(--color-text-muted);
}

.meter:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.meter:hover {
  background: var(--color-hover);
}

.high {
  color: var(--color-warning);
}

circle {
  fill: none;
  stroke: var(--color-border);
  /* The line and the ring of a circle of an icon at this size. */
  stroke-width: 1.333;
}

.used {
  stroke: currentColor;
  rotate: -90deg;
  transform-origin: center;
}

[popover] {
  position-area: top span-left;
  position-try-fallbacks: flip-block, flip-inline;
  width: 360px;
  max-width: calc(100vw - var(--space-16));
  max-height: calc(100vh - var(--space-48));
  margin: var(--space-4) 0;
  padding: var(--space-16);
  border: 0;
  --line: var(--color-border);
  border-radius: var(--radius-12);
  background: var(--color-raised);
  overflow: auto;
  color: inherit;
  font: var(--text-ui);
  box-shadow: var(--shadow-overlay);
}

[popover]:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}
</style>
