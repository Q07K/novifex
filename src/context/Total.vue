<script setup>
// How full the context is. The same number as in the ring and as the sum of the parts.
import { computed } from 'vue'
import { partOf } from './parts.js'
import { exact, t } from './texts.js'

/** `context` is an answer of the engine, or the meter of a chat that has no parts. */
const props = defineProps({ context: { type: Object, required: true }, guess: Boolean })
const part = computed(() => partOf(props.context))
const tokens = computed(() => {
  const { used, window } = props.context
  if (props.guess) return t('about', { used: exact(used) })
  return window ? t('of', { used: exact(used), window: exact(window) }) : t('only', { used: exact(used) })
})
</script>

<template>
  <div class="total numbers">
    <template v-if="part !== null">
      <p class="large">{{ t('part', { part }) }}</p>
      <p class="muted">{{ tokens }}</p>
    </template>
    <p v-else class="large">{{ tokens }}</p>
  </div>
</template>

<style scoped>
.total {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0 var(--space-12);
}

.large {
  font: var(--text-heading);
}
</style>
