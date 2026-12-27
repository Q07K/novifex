<script setup>
// The parts of a page as switches in its bar, in the slot `title` of ui/Pane.vue:
// <Switches v-model="part" name="extend" :label="t('title')" :options="[{ value: 'skills', label: t('skills'), count: 7 }]" />
// What they switch is role="tabpanel" with :aria-labelledby="`extend-${part}`". The arrows go round.
const value = defineModel({ type: String, required: true })
const props = defineProps({ name: { type: String, required: true }, label: { type: String, required: true }, options: { type: Array, required: true } })

function move(event) {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key]
  if (!step) return
  const now = props.options.findIndex((option) => option.value === value.value)
  const next = (now + step + props.options.length) % props.options.length
  value.value = props.options[next].value
  event.currentTarget.children[next].focus()
}
</script>

<template>
  <div class="switches" role="tablist" :aria-label="label" @keydown="move">
    <button v-for="option in options" :id="`${name}-${option.value}`" :key="option.value" type="button" role="tab" class="row" :aria-selected="value === option.value" :tabindex="value === option.value ? 0 : -1" @click="value = option.value">
      {{ option.label }}<span v-if="option.count != null" class="muted caption numbers">{{ option.count }}</span>
    </button>
  </div>
</template>

<style scoped>
/* In a narrow pane they wrap, and the bar grows with them. */
.switches {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4);
  padding-block: var(--space-4);
}

.row {
  width: auto;
  padding: 0 var(--space-12);
  white-space: nowrap;
}

.row:not([aria-selected='true']):hover {
  background: var(--color-hover);
}

.row[aria-selected='true'] {
  background: var(--tint-picked);
}
</style>
