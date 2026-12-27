<script setup>
// A label around one control: <Field label="Address" v-slot="{ id, invalid }"><input :id="id" class="input" ... /></Field>
import { OctagonX } from './icons.js'
import { useId } from 'vue'

defineProps({ label: { type: String, required: true }, hint: { type: String, default: '' }, error: { type: String, default: '' } })
const id = useId()
</script>

<template>
  <div class="field">
    <label :for="id">{{ label }}</label>
    <slot :id="id" :invalid="error ? 'true' : null" :described="`${id}-more`" />
    <p v-if="error" :id="`${id}-more`" class="error caption" role="alert"><OctagonX :size="16" aria-hidden="true" />{{ error }}</p>
    <p v-else-if="hint" :id="`${id}-more`" class="muted caption">{{ hint }}</p>
  </div>
</template>

<style scoped>
.field {
  display: grid;
  gap: var(--space-4);
}

label {
  font-weight: var(--weight-medium);
}

.error {
  display: flex;
  gap: var(--space-4);
  color: var(--color-danger);
}
</style>
