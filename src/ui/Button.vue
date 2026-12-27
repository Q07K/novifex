<script setup>
// kind: "primary" (one on a screen at most), "plain", "quiet" (no edge until hovered) or "danger".
// With `label` only the icon shows, and the label is read out and shown as a tooltip.
defineProps({
  kind: { type: String, default: 'plain' },
  size: { type: String, default: 'medium' },
  icon: { type: [Object, Function], default: null },
  label: { type: String, default: '' },
  /** Shows that it is working and cannot be pressed again. It stays enabled, because a disabled button loses the keyboard. */
  busy: Boolean,
  disabled: Boolean,
})
const stop = (event) => (event.preventDefault(), event.stopImmediatePropagation())
</script>

<template>
  <button
    type="button"
    class="button"
    :class="[kind, size, { alone: label }]"
    :disabled="disabled"
    :aria-disabled="busy || null"
    :aria-label="label || null"
    :title="label || null"
    :aria-busy="busy || null"
    @click.capture="busy && stop($event)"
  >
    <component :is="icon" v-if="icon" :size="16" aria-hidden="true" />
    <slot v-if="!label" />
  </button>
</template>

<style scoped>
.button {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  gap: var(--space-8);
  height: var(--control-medium);
  padding: 0 var(--space-12);
  border: 0;
  --line: var(--color-border-control);
  border-radius: var(--radius-8);
  background: var(--color-raised);
  font-weight: var(--weight-medium);
  white-space: nowrap;
  transition: background var(--duration-fast) var(--ease-out);
}

.button:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

/* A frame with little room sets `--room: narrow`. Then a button with an icon shows only that. Screen readers still get the words. */
@container style(--room: narrow) {
  .button:has(> svg) {
    gap: 0;
    width: var(--control-medium);
    padding: 0;
    font-size: 0;
  }
}

.small {
  height: var(--control-small);
  padding: 0 var(--space-8);
  border-radius: var(--radius-4);
  font: var(--text-caption);
  font-weight: var(--weight-medium);
}

.alone {
  width: var(--control-medium);
  padding: 0;
}

.alone.small {
  width: var(--control-small);
}

/* On a ground of its own, a frame sets `--button-hover`. */
.button:hover {
  background: var(--button-hover, var(--color-active));
}

.button:active {
  --line: var(--color-text);
}

.primary {
  --line: transparent;
  background: var(--color-accent);
  color: var(--color-on-accent);
}

.primary:hover {
  background: var(--color-accent-hover);
}

.primary:active {
  --line: transparent;
  background: var(--color-accent-active);
}

.quiet {
  --line: transparent;
  background: transparent;
}

.danger {
  --line: transparent;
  background: var(--color-danger-solid);
  color: var(--color-on-danger);
}

.danger:hover {
  background: var(--color-danger-solid-hover);
}

.danger:active {
  --line: transparent;
  background: var(--color-danger-solid-active);
}

.button:disabled,
.button[aria-disabled] {
  --line: var(--color-border);
  background: var(--color-surface);
  color: var(--color-text-disabled);
}
</style>
