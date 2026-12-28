<script setup>
// One of a few values, each with a sentence: <Choice v-model="mode" label="..." :options="[{ value, label, text }]" />
import { useId } from 'vue'

const value = defineModel({ type: String })
defineProps({ label: { type: String, required: true }, options: { type: Array, required: true } })
const name = useId()
</script>

<template>
  <div class="choice" role="radiogroup" :aria-label="label">
    <label v-for="option in options" :key="option.value">
      <input v-model="value" type="radio" :name="name" :value="option.value" />
      <span>{{ option.label }}<span v-if="option.text" class="muted text">{{ option.text }}</span></span>
    </label>
  </div>
</template>

<style scoped>
.choice {
  display: grid;
  gap: var(--space-4);
  justify-items: start;
}

label {
  display: flex;
  gap: var(--space-8);
  padding: var(--space-4) 0;
}

input {
  margin: var(--space-2) 0;
}

.text {
  display: block;
}
</style>
