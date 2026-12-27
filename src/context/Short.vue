<script setup>
// The short view behind the ring: how full the context is, what fills it most, and the ways to the rest.
import { ArrowUpRight } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { rulesCut } from '../chat/texts.js'
import { open } from '../layout/layout.js'
import Button from '../ui/Button.vue'
import Bar from './Bar.vue'
import PartRow from './PartRow.vue'
import { useContext } from './reading.js'
import { nameOf, programOf, t } from './texts.js'
import Total from './Total.vue'

const props = defineProps({ view: { type: Object, required: true } })
const emit = defineEmits(['leave'])
/** More rows than that are for the tab. */
const ROWS = 6

const card = computed(() => props.view.card)
const { context, problem, read } = useContext(() => card.value.id, () => !card.value.guest)
const cut = computed(() => props.view.items.findLast(({ what }) => what.rules_cut)?.what.rules_cut)
const lit = ref('')
/** What nobody can explain is last in the tab, but here it must not be missing when it is large. */
const rows = computed(() => context.value.parts.toSorted((a, b) => b.tokens - a.tokens).slice(0, ROWS))

function show(part = '') {
  emit('leave')
  open({ pane: 'context', chat: card.value.id, part }, { where: 'side' })
}
</script>

<template>
  <div class="short">
    <template v-if="card.guest">
      <template v-if="view.meter.used">
        <Total :context="view.meter" />
        <p>{{ t('guest', { name: programOf(card.guest) }) }}</p>
      </template>
      <p v-else>{{ t('guestEarly', { name: programOf(card.guest) }) }}</p>
    </template>
    <template v-else-if="context?.parts.length">
      <Total :context="context" :guess="!context.counted" />
      <Bar v-model:lit="lit" :context="context" @choose="show" />
      <ul :aria-label="t('parts')" @pointerleave="lit = ''">
        <li v-for="part in rows" :key="part.kind">
          <button type="button" class="row" :class="{ lit: part.kind === lit }" @click="show(part.kind)" @pointerenter="lit = part.kind" @focus="lit = part.kind" @blur="lit = ''">
            <PartRow :kind="part.kind" :name="nameOf(part.kind)" :tokens="part.tokens" :whole="context.window" />
          </button>
        </li>
      </ul>
      <p v-if="cut">{{ rulesCut(cut) }}</p>
      <p v-if="!context.counted" class="muted">{{ t('guessed') }}</p>
      <button type="button" class="seemore" @click="show()">{{ t('details') }}</button>
    </template>
    <template v-else-if="context">
      <p class="strong">{{ t('early') }}</p>
      <p class="muted">{{ t('earlyText') }}</p>
    </template>
    <template v-else-if="problem">
      <p role="alert">{{ t('failed') }}. {{ problem }}</p>
      <Button @click="read">{{ t('again') }}</Button>
    </template>
    <p v-else class="muted" role="status">{{ t('loading') }}</p>
  </div>
</template>

<style scoped>
.seemore:not(:focus-visible) {
  outline: var(--border-thin) solid transparent;
  outline-offset: calc(-1 * var(--border-thin));
}

.seemore {
  justify-self: center;
  padding: var(--space-4) var(--space-8);
  border: 0;
  background: none;
  color: var(--color-text-muted);
  font: inherit;
  cursor: pointer;
}

.short {
  --ground: var(--color-raised);
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

ul {
  margin: 0 calc(-1 * var(--space-8));
  padding: 0;
  list-style: none;
}

.row {
  gap: var(--space-12);
}

.row:hover,
.lit {
  background: var(--color-active);
}

.strong {
  font-weight: var(--weight-semibold);
}
</style>
