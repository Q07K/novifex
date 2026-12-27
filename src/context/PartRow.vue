<script setup>
// What every row of the parts shows: the colour, the name, the tokens and their share. `kind` can also be "reserve" or "free".
import { colourOf } from './colours.js'
import { shareOf, short } from './texts.js'

defineProps({
  kind: { type: String, required: true },
  name: { type: String, required: true },
  tokens: { type: Number, required: true },
  whole: { type: Number, required: true },
  /** How many things are in it. */
  count: { type: Number, default: 1 },
})
</script>

<template>
  <span class="swatch" :class="kind" :style="colourOf(kind)" aria-hidden="true" />
  <span class="clip">{{ name }}<span v-if="count > 1" class="count caption muted numbers">{{ count }}</span></span>
  <span class="numbers tokens">{{ short(tokens) }}</span>
  <span v-if="whole" class="numbers muted share">{{ shareOf(tokens, whole) }}</span>
</template>

<style scoped>
.swatch {
  flex: none;
  width: 12px;
  height: 12px;
  border-radius: 2px;
  background: var(--part);
  forced-color-adjust: none;
}

.reserve {
  background: repeating-linear-gradient(135deg, var(--color-border-control) 0 2px, transparent 2px 4px);
}

.reserve,
.free {
  border: var(--border-thin) solid var(--color-border-control);
}

.free {
  background: transparent;
}

.clip {
  flex: 1;
}

.count {
  margin-inline-start: var(--space-8);
}

.tokens,
.share {
  flex: none;
  text-align: end;
}

.share {
  min-width: 48px;
}
</style>
