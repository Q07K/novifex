<script setup>
// A message inside the page. Buttons go into the default slot after the text.
import { Check, CircleCheck, Info, OctagonX, TriangleAlert } from './icons.js'

// tone: "info", "success", "warning", "danger", or without a colour of its own: "plain" for what is done and "hint".
defineProps({ tone: { type: String, default: 'info' }, text: { type: String, required: true } })
const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: OctagonX, plain: Check, hint: Info }
</script>

<template>
  <div class="banner" :class="tone" :role="tone === 'danger' ? 'alert' : 'status'">
    <component :is="icons[tone]" :size="16" aria-hidden="true" />
    <p>{{ text }}</p>
    <slot />
  </div>
</template>

<style scoped>
.banner {
  --tone: var(--color-info);
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-large);
  padding: var(--space-8) var(--space-12);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-8);
  background: var(--color-info-subtle);
}

.banner:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.banner > svg {
  flex: none;
  color: var(--mark, var(--tone));
}

.plain,
.hint {
  --tone: var(--color-text-muted);
  background: transparent;
}

p {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.success {
  --tone: var(--color-success);
  background: var(--color-success-subtle);
}

.warning {
  --tone: var(--color-warning);
  --mark: var(--color-warning-mark);
  background: var(--color-warning-subtle);
}

.danger {
  --tone: var(--color-danger);
  --mark: var(--color-danger-mark);
  background: var(--color-danger-subtle);
}
</style>
