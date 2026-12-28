<script setup>
// A button that shows a choice and opens the others, each with a sentence about it.
// options: [{ value, label, about, icon, tone, disabled }]
import { Check, ChevronDown } from '../ui/icons.js'
import { computed, nextTick, useId, useTemplateRef } from 'vue'
import { moveIn } from '../ui/menu-keys.js'

defineOptions({ inheritAttrs: false })
const value = defineModel({ type: String, required: true })
const props = defineProps({
  label: { type: String, required: true },
  options: { type: Array, required: true },
  empty: { type: String, default: '' },
  icon: { type: [Object, Function], default: null },
  /** With an edge, for a form. Without one, for the message box. */
  edge: Boolean,
})
const emit = defineEmits(['open'])
const id = useId()
const list = useTemplateRef('list')
const now = computed(() => props.options.find((option) => option.value === value.value))

async function toggled(event) {
  if (event.newState !== 'open') return
  emit('open')
  await nextTick()
  const all = [...list.value.querySelectorAll('button:not(:disabled)')]
  ;(all.find((button) => button.ariaChecked === 'true') ?? all[0])?.focus()
}

function choose(option) {
  list.value.hidePopover()
  value.value = option.value
}
</script>

<template>
  <button v-bind="$attrs" type="button" class="pick" :class="[now?.tone, { edge }]" :popovertarget="id" :style="`anchor-name: --${id}`" :aria-label="`${label}: ${now?.label ?? empty}`" :title="`${label}: ${now?.label ?? empty}`">
    <component :is="now?.icon ?? icon" v-if="now?.icon ?? icon" :size="16" aria-hidden="true" />
    <span class="clip">{{ now?.label ?? empty }}</span>
    <ChevronDown :size="16" aria-hidden="true" />
  </button>
  <div :id="id" ref="list" popover role="menu" :aria-label="label" :style="`position-anchor: --${id}`" @toggle="toggled" @keydown="moveIn">
    <p class="caption muted">{{ label }}</p>
    <button v-for="option in options" :key="option.value" type="button" role="menuitemradio" class="row" :aria-checked="option.value === value" :disabled="option.disabled" @click="choose(option)">
      <component :is="option.icon" v-if="option.icon" :size="16" aria-hidden="true" />
      <span class="texts"><span>{{ option.label }}</span><span v-if="option.about" class="caption about">{{ option.about }}</span></span>
      <Check v-if="option.value === value" class="tick" :size="16" aria-hidden="true" />
    </button>
    <div v-if="$slots.default" class="foot caption muted"><slot /></div>
  </div>
</template>

<style scoped>
.pick {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  min-width: 0;
  height: var(--control-medium);
  padding: 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-8);
  background: transparent;
  color: var(--color-text-muted);
}

.pick:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.pick > svg {
  flex: none;
}

.pick:hover {
  background: var(--button-hover, var(--color-active));
}

.pick.warning {
  color: var(--color-warning);
}

.pick.warning svg {
  color: var(--color-warning-mark);
}

.edge {
  --line: var(--color-border-control);
  background: var(--color-canvas);
  color: var(--color-text);
}

[popover] {
  position-area: top span-right;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  width: max-content;
  min-width: 240px;
  max-width: min(400px, calc(100vw - var(--space-32)));
  max-height: 60vh;
  margin: var(--space-4) 0;
  padding: var(--space-4);
  overflow: auto;
  border: 0;
  --line: var(--color-border);
  border-radius: var(--radius-12);
  background: var(--color-raised);
  color: inherit;
  box-shadow: var(--shadow-overlay);
}

[popover]:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

[popover] > p,
.foot {
  padding: var(--space-4) var(--space-8);
}

.row {
  align-items: start;
  padding-block: var(--space-4);
}

.row > svg {
  flex: none;
  margin-block: var(--space-2);
}

.row:disabled {
  color: var(--color-text-disabled);
}

.texts {
  display: grid;
  min-width: 0;
  overflow-wrap: anywhere;
}

.about {
  color: var(--color-text-muted);
}

.tick {
  margin-inline-start: auto;
}
</style>
