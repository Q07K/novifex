<script setup>
// A number of the selection. Enter, leaving the field and the arrow keys change it. Null means that the layers differ.
import { ref, watch } from 'vue'
import { readNumber } from './values.js'
import { t } from './words.js'

const props = defineProps({ label: { type: String, required: true }, value: { type: Number, default: null }, least: { type: Number, default: -Infinity }, most: { type: Number, default: Infinity } })
const emit = defineEmits(['change', 'done'])
const shown = () => (props.value === null ? '' : String(props.value))
const text = ref(shown())
watch(() => props.value, () => (text.value = shown()))

const send = (number) => emit('change', Math.min(props.most, Math.max(props.least, number)))

function enter() {
  try {
    if (text.value.trim() && text.value !== shown()) send(readNumber(text.value, props.label))
  } catch {
    // Not a number: what was there comes back.
  }
  text.value = shown()
  emit('done')
}

function step(event, sign) {
  if (props.value !== null) send(props.value + sign * (event.shiftKey ? 10 : 1))
}
</script>

<template>
  <label>
    <span class="caption muted">{{ label }}</span>
    <input
      v-model="text" class="input numbers" inputmode="decimal" :placeholder="value === null ? t('mixed') : ''" @blur="enter"
      @keydown.enter="enter" @keydown.up.prevent="step($event, 1)" @keydown.down.prevent="step($event, -1)"
    />
  </label>
</template>

<style scoped>
label {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

.input {
  padding: 0 var(--space-8);
}
</style>
