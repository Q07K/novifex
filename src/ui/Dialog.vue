<script setup>
// <Dialog v-if="open" title="Delete this chat?" @close="open = false"> text <template #actions> buttons </template> </Dialog>
// The slot "whole" replaces all that is inside, for a window that is no question. Its heading takes the `id`.
import { onBeforeUnmount, onMounted, useId, useTemplateRef } from 'vue'

defineProps({ title: { type: String, required: true }, wide: Boolean })
const emit = defineEmits(['close'])
const id = useId()
const dialog = useTemplateRef('dialog')
onMounted(() => dialog.value.showModal())
// Closing gives the keyboard back to where it was before.
onBeforeUnmount(() => dialog.value.close())

/** After the last button, the browser would let Tab leave the window, and it does not come back by itself. */
function round(event) {
  const all = [...dialog.value.querySelectorAll('a[href], button, input, select, textarea, summary, [tabindex]')].filter((e) => e.tabIndex >= 0 && !e.disabled && e.checkVisibility())
  const [end, start] = event.shiftKey ? [all[0], all.at(-1)] : [all.at(-1), all[0]]
  if (![end, event.shiftKey && dialog.value].includes(document.activeElement)) return
  event.preventDefault()
  start?.focus()
}
</script>

<template>
  <dialog ref="dialog" :class="{ wide }" :aria-labelledby="id" @cancel.prevent="emit('close')" @keydown.tab="round" @mousedown.self="emit('close')">
    <slot name="whole" :id="id">
      <div class="inside">
        <h1 :id="id">{{ title }}</h1>
        <div class="content"><slot /></div>
        <div v-if="$slots.actions" class="actions"><slot name="actions" /></div>
      </div>
    </slot>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(480px, calc(100vw - var(--space-32)));
  /* The first row stays free, because the buttons of the window are there. */
  max-height: calc(100vh - 2 * 40px);
  padding: 0;
  border: 0;
  --line: var(--color-border);
  border-radius: var(--radius-16);
  background: var(--color-raised);
  color: inherit;
  box-shadow: var(--shadow-dialog);
}

dialog:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.wide {
  width: min(800px, calc(100vw - var(--space-32)));
}

dialog::backdrop {
  background: var(--color-scrim);
}

.inside {
  display: grid;
  gap: var(--space-16);
  padding: var(--space-24);
}

/* A name in it can be long and without a space. */
h1 {
  overflow-wrap: anywhere;
}

.content {
  display: grid;
  gap: var(--space-12);
  min-width: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-8);
}
</style>
