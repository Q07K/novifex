<script setup>
// The list of a field in a page that we draw, because no picture of the page has it: { options, box }.
import { Check } from '../ui/icons.js'
import { moveIn } from '../ui/menu-keys.js'
import { nextTick, onMounted, useTemplateRef } from 'vue'

const props = defineProps({ list: { type: Object, required: true } })
const emit = defineEmits(['choose', 'close'])
const root = useTemplateRef('root')
const shown = props.list.options.map((option, number) => ({ ...option, number })).filter(({ hidden }) => !hidden)

onMounted(async () => {
  root.value.showPopover()
  await nextTick()
  const all = root.value.querySelector('[aria-selected=true]:not(:disabled)') ?? root.value.querySelector('button:not(:disabled)')
  all?.focus()
})
/** It also closes by itself: with Escape, or by a press somewhere else. */
const toggled = ({ newState }) => newState === 'closed' && emit('close')
function choose({ number }) {
  emit('choose', number)
  root.value.hidePopover()
}
</script>

<template>
  <span class="field" :style="{ left: `${list.box.x}px`, top: `${list.box.y}px`, width: `${list.box.width}px`, height: `${list.box.height}px` }" />
  <div ref="root" popover role="listbox" :style="{ minWidth: `${list.box.width}px` }" @toggle="toggled" @keydown="moveIn">
    <template v-for="(option, n) in shown" :key="option.number">
      <p v-if="option.group && option.group !== shown[n - 1]?.group" class="group caption muted">{{ option.group }}</p>
      <button type="button" role="option" class="row" :aria-selected="option.chosen" :disabled="option.disabled" @click="choose(option)">
        <span class="clip">{{ option.text }}</span>
        <Check v-if="option.chosen" class="tick" :size="16" aria-hidden="true" />
      </button>
    </template>
  </div>
</template>

<style scoped>
.field {
  position: absolute;
  pointer-events: none;
  anchor-name: --page-list;
}

[popover] {
  position-anchor: --page-list;
  position-area: bottom span-right;
  position-try-fallbacks: flip-block, flip-inline, --short;
  max-width: 480px;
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

@position-try --short {
  position-area: bottom span-right;
  max-height: calc(100% - var(--space-8));
}

.group {
  padding: var(--space-4) var(--space-8);
}

.row:disabled {
  color: var(--color-text-disabled);
}

.tick {
  flex: none;
  margin-inline-start: auto;
}
</style>
