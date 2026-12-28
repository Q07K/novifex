<script setup>
// How much the model thinks: a button, and a scale of four bars in a panel.
import { ChevronDown, RotateCcw } from '../ui/icons.js'
import { computed, nextTick, useId, useTemplateRef } from 'vue'
import { short } from '../context/texts.js'
import { LEVELS, costOf, levelAfter } from './levels.js'
import { lasting, t } from './texts.js'

const props = defineProps({
  /** The meter of the chat. Without one, there is nothing to read again. */
  meter: { type: Object, default: null },
})
const level = defineModel({ type: String, required: true })
const id = useId()
const panel = useTemplateRef('panel')
const step = computed(() => LEVELS.indexOf(level.value))
const nameOf = (one) => t(`level_${one || 'own'}`)
const words = computed(() => `${t('level')}: ${nameOf(level.value)}`)
const cost = computed(() => props.meter && costOf(props.meter, level.value))
/** With which level the server has read the chat. Only shown while another one is chosen. */
const before = computed(() => (cost.value?.moved ? (props.meter.effort ?? '') : null))
const costs = computed(() => {
  const { tokens, time, moved, maybe } = cost.value
  const text = t(maybe ? 'levelMaybe' : moved ? 'levelMoved' : 'levelCost', { tokens: short(tokens) })
  return time === null ? text : `${text} ${t(maybe ? 'levelAtMost' : 'levelTime', { time: lasting(Math.max(1000, time)) })}`
})
const stopOf = (one) => panel.value.querySelectorAll('[role=radio]')[Math.max(0, LEVELS.indexOf(one))]
const toggled = (event) => event.newState === 'open' && nextTick(() => stopOf(level.value).focus())
function key(event) {
  const goal = levelAfter(event.key, level.value)
  if (!goal) return
  event.preventDefault()
  event.stopPropagation()
  level.value = goal
  stopOf(goal).focus()
}
function byServer() {
  level.value = ''
  // The button goes grey and would lose the keyboard.
  stopOf('').focus()
}
</script>

<template>
  <button type="button" class="open" :popovertarget="id" :style="`anchor-name: --${id}`" :aria-label="words" :title="words">
    <span class="word">{{ t('levelShort') }}</span>{{ nameOf(level) }}<ChevronDown :size="16" aria-hidden="true" />
  </button>
  <div :id="id" ref="panel" popover role="dialog" :aria-label="t('level')" :style="`position-anchor: --${id}`" @toggle="toggled">
    <p class="ends"><span class="muted">{{ t('level') }}</span><span class="now">{{ nameOf(level) }}</span></p>
    <div class="stops" :class="{ own: step < 0 }" role="radiogroup" :aria-label="t('level')" @keydown="key">
      <button v-for="(one, n) in LEVELS" :key="one" type="button" role="radio" :aria-checked="one === level" :aria-label="nameOf(one)" :title="nameOf(one)" :tabindex="n === Math.max(step, 0) ? 0 : -1" :class="{ on: n <= step }" @click="level = one">
        <i /><b v-if="one === before" class="was" />
      </button>
    </div>
    <p class="caption muted ends"><span>{{ t('levelLess') }}</span><span>{{ t('levelMore') }}</span></p>
    <p class="caption about">{{ t(`levelAbout_${level || 'own'}`) }}</p>
    <p v-if="cost" class="caption cost" :class="{ moved: cost.moved }" role="status"><RotateCcw :size="16" aria-hidden="true" /><span>{{ costs }}</span></p>
    <button type="button" class="link caption" :disabled="!level" @click="byServer">{{ t('levelOwn') }}</button>
  </div>
</template>

<style scoped>
.open {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  height: var(--control-medium);
  padding: 0 var(--space-8);
  border: 0;
  border-radius: var(--radius-8);
  background: transparent;
  color: var(--color-text-muted);
  white-space: nowrap;
}
/* Forced colours need an edge. */
.open:not(:focus-visible) {
  outline: var(--border-thin) solid transparent;
  outline-offset: calc(-1 * var(--border-thin));
}
.open:hover {
  background: var(--color-hover);
}
@container chat (width < 480px) {
  .word {
    display: none;
  }
}
[popover] {
  position-area: top span-left;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  width: 280px;
  max-width: calc(100vw - var(--space-16));
  margin: var(--space-4) 0;
  padding: var(--space-12);
  border: 0;
  border-radius: var(--radius-12);
  background: var(--color-raised);
  color: inherit;
  box-shadow: var(--shadow-overlay);
}
[popover]:popover-open {
  display: grid;
  gap: var(--space-4);
}
[popover]:not(:focus-visible) {
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
}
.ends {
  display: flex;
  justify-content: space-between;
}
.now {
  font-weight: var(--weight-medium);
}
.stops {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: var(--space-4);
}
.stops button {
  position: relative;
  display: grid;
  align-content: start;
  min-height: var(--control-small);
  padding: var(--space-8) 0;
  border: 0;
  border-radius: var(--radius-4);
  background: transparent;
}
i {
  display: block;
  box-sizing: border-box;
  height: 8px;
  border: var(--border-thin) solid var(--color-border-control);
  border-radius: var(--radius-4);
  transition: background var(--duration-fast) var(--ease-out);
}
.on i {
  border-color: var(--color-accent);
  background: var(--color-accent);
}
.stops button:hover i {
  border-color: var(--color-text);
}
/* Nobody knows how much the server lets the model think. */
.own i {
  border-style: dashed;
}
/* Where the chat has been until now. */
.was {
  position: absolute;
  top: 18px;
  left: 50%;
  width: 4px;
  height: 4px;
  translate: -50%;
  border-radius: var(--radius-full);
  background: var(--color-text-muted);
}
.about {
  min-height: 16px;
}
/* As high for every level, so that the scale stays under the mouse. */
.cost {
  box-sizing: border-box;
  display: flex;
  gap: var(--space-4);
  min-height: 48px;
  padding: var(--space-8);
  border-radius: var(--radius-8);
  background: var(--color-surface);
  color: var(--color-text-muted);
}
.cost svg {
  flex: none;
}
.moved {
  background: var(--color-info-subtle);
  color: var(--color-text);
}
.moved svg {
  color: var(--color-info);
}
.link {
  justify-self: start;
  min-height: var(--control-small);
  margin-inline-start: calc(-1 * var(--space-4));
  padding: 0 var(--space-4);
  border: 0;
  border-radius: var(--radius-4);
  background: transparent;
  color: var(--color-link);
}
.link:hover {
  background: var(--color-active);
}
.link:disabled {
  background: transparent;
  color: var(--color-text-muted);
}
</style>
