<script setup>
// A button that opens a list: <Menu label="More" :icon="Ellipsis" :items="[{ label, icon, keys, danger, disabled, checked, run }]" />
// `null` in the list draws a line. The button can also be a slot: <template #button="{ props }"><Button v-bind="props" /></template>
import { Check } from './icons.js'
import { computed, nextTick, useId, useTemplateRef } from 'vue'
import Button from './Button.vue'
import { moveIn } from './menu-keys.js'

const props = defineProps({
  label: { type: String, required: true },
  icon: { type: [Object, Function], default: null },
  size: { type: String, default: 'medium' },
  kind: { type: String, default: 'quiet' },
  items: { type: Array, required: true },
})
const id = useId()
const list = useTemplateRef('list')
const button = computed(() => ({ popovertarget: id, 'aria-haspopup': 'menu', style: `anchor-name: --${id}` }))

async function opened(event) {
  if (event.newState !== 'open') return
  await nextTick()
  list.value.querySelector('button:not(:disabled)')?.focus()
}

/** What is cut can be read in a tooltip. */
const readable = ({ target }) => (target.title = target.scrollWidth > target.clientWidth ? target.textContent : '')

function choose(item) {
  list.value.hidePopover()
  item.run()
}
</script>

<template>
  <slot name="button" :props="button">
    <Button v-bind="button" :kind="kind" :size="size" :icon="icon" :label="label" />
  </slot>
  <div :id="id" ref="list" popover role="menu" :aria-label="label" :style="`position-anchor: --${id}`" @toggle="opened" @keydown="moveIn">
    <template v-for="(item, n) in props.items" :key="n">
      <hr v-if="!item" />
      <button v-else type="button" role="menuitem" class="row" :class="{ danger: item.danger }" :disabled="item.disabled" @click="choose(item)">
        <component :is="item.icon" v-if="item.icon" :size="16" aria-hidden="true" />
        <span class="clip" @pointerenter="readable">{{ item.label }}</span>
        <span v-if="item.keys" class="keys caption">{{ item.keys }}</span>
        <Check v-if="item.checked" class="tick" :size="16" aria-label="✓" />
      </button>
    </template>
  </div>
</template>

<style scoped>
[popover] {
  position-area: bottom span-right;
  position-try-fallbacks: --above, flip-inline, --above-left, --short, --short-left;
  min-width: 160px;
  max-width: 320px;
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

/* Over the buttons of the window lies something that gets the mouse before the page, see frame.rs. No menu reaches up there. */
@position-try --above {
  position-area: top span-right;
  top: 40px;
}

@position-try --above-left {
  position-area: top span-left;
  top: 40px;
}

/* Neither above nor below is place for all of it. */
@position-try --short {
  position-area: bottom span-right;
  max-height: calc(100% - var(--space-8));
}

@position-try --short-left {
  position-area: bottom span-left;
  max-height: calc(100% - var(--space-8));
}

hr {
  height: 1px;
  margin: var(--space-4) 0;
  border: 0;
  background: var(--color-border);
}

.row > svg {
  flex: none;
}

.danger {
  color: var(--color-danger);
}

.row:disabled {
  color: var(--color-text-disabled);
}

.tick,
.keys {
  margin-inline-start: auto;
}

.keys {
  flex: none;
  padding-inline-start: var(--space-16);
}

.row:not(:disabled) > .keys {
  color: var(--color-text-muted);
}
</style>
