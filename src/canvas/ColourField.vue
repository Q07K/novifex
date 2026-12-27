<script setup>
// A colour of the selection: "#rrggbb", "none", "picture", or "mixed" when there is no single one.
import { X } from '../ui/icons.js'
import { ref, watch } from 'vue'
import Button from '../ui/Button.vue'
import { readColour, toHex } from './values.js'
import { t } from './words.js'

const props = defineProps({ label: { type: String, required: true }, value: { type: String, required: true } })
const emit = defineEmits(['change', 'done'])
const shown = () => (props.value.startsWith('#') ? props.value : '')
const text = ref(shown())
watch(() => props.value, () => (text.value = shown()))

function enter() {
  try {
    const colour = text.value !== shown() && readColour(text.value)
    if (colour) emit('change', toHex(colour))
  } catch {
    // Not a colour: what was there comes back.
  }
  text.value = shown()
  emit('done')
}
</script>

<template>
  <div class="colour" role="group" :aria-label="label">
    <span class="caption muted">{{ label }}</span>
    <div>
      <input
        type="color" :class="{ empty: value === 'none' }" :value="shown() || '#ffffff'" :aria-label="t('pick', { name: label })"
        @input="emit('change', $event.target.value)" @change="emit('done')"
      />
      <input v-model="text" class="input numbers" spellcheck="false" :aria-label="label" :placeholder="t({ none: 'noColour', picture: 'picture' }[value] ?? 'mixed')" @blur="enter" @keydown.enter="enter" />
      <Button v-if="value !== 'none'" kind="quiet" :icon="X" :label="`${t('noColour')}: ${label}`" @click="emit('change', 'none'), emit('done')" />
    </div>
  </div>
</template>

<style scoped>
.colour {
  display: grid;
  gap: var(--space-4);
}

.colour > div {
  display: flex;
  gap: var(--space-4);
}

.input {
  flex: 1;
  min-width: 0;
  padding: 0 var(--space-8);
}

[type='color'] {
  flex: none;
  width: 32px;
  height: 32px;
  padding: var(--space-4);
  border: 0;
  --line: var(--color-border-control);
  border-radius: var(--radius-8);
  background: var(--color-canvas);
}

[type='color']:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

/* Nothing is painted: a line through the field, as well as the words next to it. */
.empty {
  background: linear-gradient(135deg, transparent 47%, var(--color-danger) 47% 53%, transparent 53%), var(--color-canvas);
}

.empty::-webkit-color-swatch-wrapper {
  opacity: 0;
}

[type='color']::-webkit-color-swatch-wrapper {
  padding: 0;
}

[type='color']::-webkit-color-swatch {
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-4);
}
</style>
