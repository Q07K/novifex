<script setup>
// What fills the context as one bar, with the room for the reply and the two places where room is made. The line below
// says what the pointer or the keyboard is on.
import { computed, ref } from 'vue'
import { colourOf } from './colours.js'
import { barOf } from './parts.js'
import { nameOf, shareOf, short, t } from './texts.js'

const props = defineProps({
  context: { type: Object, required: true },
  /** Names the two marks. Without it, only their lines are there. */
  named: Boolean,
})
/** The kind that is lit up here and in the rows, or ''. */
const lit = defineModel('lit', { type: String, default: '' })
const emit = defineEmits(['choose'])
const bar = computed(() => barOf(props.context))
const said = (part, tokens) => [t('size', { part, tokens: short(tokens) }), shareOf(tokens, props.context.window)].filter(Boolean).join(' · ')
const about = computed(() => {
  const part = bar.value.parts.find(({ kind }) => kind === lit.value)
  if (part) return said(nameOf(part.kind), part.tokens)
  if (lit.value === 'reserve') return said(t('reserve'), bar.value.reserve.tokens)
  return props.context.window ? said(t('free'), bar.value.free) : ''
})
const box = ({ from, size }) => ({ left: `${from}%`, width: `max(2px, ${size}% - 2px)` })

// The whole bar is one stop for the Tab key, and the arrows walk in it.
const at = ref(0)
function walk(event) {
  const last = bar.value.parts.length - 1
  const to = { ArrowRight: at.value + 1, ArrowLeft: at.value - 1, Home: 0, End: last }[event.key]
  if (to === undefined) return
  event.preventDefault()
  at.value = Math.min(last, Math.max(0, to))
  event.currentTarget.children[at.value]?.focus()
}
</script>

<template>
  <div class="bar" :class="{ named, picked: bar.parts.some(({ kind }) => kind === lit) }" @pointerleave="lit = ''">
    <div class="track">
      <div role="toolbar" :aria-label="t('bar')" @keydown="walk">
        <button
          v-for="(part, n) in bar.parts"
          :key="part.kind"
          type="button"
          class="part"
          :class="{ lit: part.kind === lit }"
          :style="{ ...box(part), ...colourOf(part.kind) }"
          :tabindex="n === Math.min(at, bar.parts.length - 1) ? 0 : -1"
          :aria-label="said(nameOf(part.kind), part.tokens)"
          @pointerenter="lit = part.kind"
          @focus="(lit = part.kind), (at = n)"
          @blur="lit = ''"
          @click="emit('choose', part.kind)"
        />
      </div>
      <div v-if="bar.reserve.size" class="reserve" :style="box(bar.reserve)" @pointerenter="lit = 'reserve'" />
      <template v-for="(place, name) in bar.marks" :key="name">
        <span v-if="place !== null" class="mark" :style="{ left: `${place}%` }" />
      </template>
    </div>
    <template v-if="named">
      <template v-for="(place, name) in bar.marks" :key="name">
        <p v-if="place !== null" class="label caption muted numbers" :style="{ width: `${place}%` }"><span>{{ t(name) }} {{ Math.round(place) }}%</span></p>
      </template>
    </template>
    <p class="about caption muted numbers" aria-hidden="true">{{ about }}</p>
  </div>
</template>

<style scoped>
.bar {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}

/* As high as something to click has to be. The bar itself is thinner. */
.track {
  position: relative;
  height: var(--control-small);
}

.track::before {
  position: absolute;
  inset: 8px 0;
  border-radius: var(--radius-4);
  background: var(--color-inset);
  box-shadow: inset 0 0 0 1px var(--color-border);
  content: '';
}

.part,
.reserve {
  position: absolute;
  height: 100%;
  padding: 0;
  border: 0;
  background: transparent;
}

.part::before,
.reserve::before {
  position: absolute;
  inset: 8px 0;
  background: var(--part);
  forced-color-adjust: none;
  transition: inset var(--duration-fast) var(--ease-out), opacity var(--duration-fast) var(--ease-out);
  content: '';
}

.part:first-child::before {
  border-radius: var(--radius-4) 0 0 var(--radius-4);
}

.picked .part:not(.lit)::before {
  opacity: 0.3;
}

.part.lit::before {
  inset: 4px 0;
}

.part:focus-visible {
  z-index: 1;
}

.reserve::before {
  border-radius: 0 var(--radius-4) var(--radius-4) 0;
  background: repeating-linear-gradient(135deg, var(--color-border-control) 0 2px, transparent 2px 6px);
}

.mark {
  position: absolute;
  inset-block: 2px;
  width: 2px;
  translate: -1px 0;
  background: var(--color-text-muted);
  box-shadow: 0 0 0 1px var(--ground, var(--color-canvas));
  pointer-events: none;
  forced-color-adjust: none;
}

/* The words end where the mark is, so that the two never meet. */
.label {
  display: flex;
  justify-content: flex-end;
  min-width: max-content;
  padding-inline-end: var(--space-4);
  border-inline-end: 2px solid var(--color-text-muted);
}

.about {
  min-height: 16px;
  margin-top: var(--space-4);
}
</style>
