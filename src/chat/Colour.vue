<script setup>
// A colour in a text, with a square of it in front. A click copies its value.
import { Check } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { attempt } from '../store.js'
import { colourIn } from './colours.js'
import { t } from './texts.js'

const props = defineProps({ text: { type: String, required: true }, code: Boolean })
const colour = computed(() => colourIn(props.text))
const copied = ref(false)

const copy = ({ type }) => attempt(async () => {
  // Whoever selects the text with the mouse does not want this.
  if (type === 'click' && !document.getSelection().isCollapsed) return
  await navigator.clipboard.writeText(props.text)
  copied.value = true
  setTimeout(() => (copied.value = false), 1500)
})
</script>

<template>
  <!-- No <button>, because its text could not be selected with what is around it. -->
  <span class="colour" role="button" tabindex="0" :title="t('copyColour', { value: text })" @click="copy" @keydown.enter.prevent="copy" @keydown.space.prevent="copy">
    <Check v-if="copied" class="square" :size="16" :aria-label="t('copied')" />
    <span v-else class="square ground"><span :style="{ backgroundColor: colour }" /></span>
    <component :is="code ? 'code' : 'span'">{{ text }}</component>
  </span>
</template>

<style scoped>
.colour {
  display: inline-flex;
  align-items: baseline;
  gap: var(--space-4);
  border-radius: var(--radius-4);
  cursor: pointer;
}

/* Its ground must not make the line higher than that of other code. */
.colour > code {
  margin-block: calc(-1 * var(--space-2));
}

.colour:hover {
  background: var(--color-active);
}

.square {
  flex: none;
  align-self: center;
  width: var(--icon-small);
  height: var(--icon-small);
}

/* The edge shows a colour that is like the page, and the pattern shows how much one lets through. */
.ground {
  display: grid;
  overflow: hidden;
  border: var(--border-thin) solid var(--color-border-control);
  border-radius: var(--radius-4);
  background: repeating-conic-gradient(var(--color-border-control) 0 25%, var(--color-canvas) 0 50%) 0 0 / 8px 8px;
}
</style>
