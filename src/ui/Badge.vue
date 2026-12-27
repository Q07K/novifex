<script setup>
// A state in one word. Show it only when it differs from normal. The icon has the colour, the word says it.
// tone: "info", "success", "warning", "danger" or "plain".
import { CircleCheck, Info, LoaderCircle, OctagonX, TriangleAlert } from './icons.js'

defineProps({ tone: { type: String, default: 'plain' }, icon: { type: [Object, Function], default: null } })
const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: OctagonX }
</script>

<template>
  <span class="badge" :class="tone"><component :is="icon ?? icons[tone]" v-if="icon || icons[tone]" :class="{ turning: icon === LoaderCircle }" :size="16" aria-hidden="true" /><slot /></span>
</template>

<style scoped>
.badge {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-small);
  font: var(--text-caption);
  font-weight: var(--weight-medium);
  white-space: nowrap;
}

.plain {
  color: var(--color-text-muted);
  font-weight: var(--weight-regular);
}

.info > svg {
  color: var(--color-info);
}

.success > svg {
  color: var(--color-success);
}

.warning > svg {
  color: var(--color-warning-mark);
}

.danger > svg {
  color: var(--color-danger-mark);
}

.turning {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}
</style>
