<script setup>
// Where the next words come: what the model does and for how long. One that waits for its turn does nothing, so it has a
// clock and says who is before it. What goes wrong stands here, too, also when a step says the rest itself.
import { Clock } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { open } from '../layout/layout.js'
import { savedServer, toAtOnce } from '../models/check.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Dots from './Dots.vue'
import { aheadOf } from './others.js'
import { t } from './texts.js'

const props = defineProps({
  view: { type: Object, required: true },
  /** Something else says what it does. */
  bare: Boolean,
  /** The text above grows, so everyone sees that it writes. */
  below: Boolean,
})
const { text, time, trouble } = inject('now')
const waits = computed(() => props.view.card.state === 'in_line')
const ahead = computed(() => (waits.value ? aheadOf(props.view.card, Object.values(state.cards)) : null))
/** One that tries again or works in another program may have given its turn away. */
const guess = computed(() => ['retrying', 'elsewhere'].includes(ahead.value?.state))
/** The server it waits for, if its settings can be changed. */
const server = computed(() => (waits.value ? savedServer(props.view.card.server) : null))
const atOnce = computed(() => ({ n: server.value?.at_once ?? 1 }))
function change() {
  toAtOnce.value = server.value.address
  open({ pane: 'settings', page: 'servers' })
}
</script>

<template>
  <div class="at-work">
    <template v-if="!bare">
      <Clock v-if="waits" :size="16" aria-hidden="true" />
      <span class="now" :class="{ unseen: below }">{{ text }}</span>
      <Dots v-if="!waits" />
      <!-- It changes every second, which nobody wants to hear. -->
      <span class="caption numbers" aria-live="off">{{ time }}</span>
      <Button v-if="ahead" class="ahead" size="small" :title="t(guess ? 'openGuess' : 'openAhead', { title: ahead.title })" @click="open({ pane: 'chat', chat: ahead.id })"><span class="clip">{{ t(guess ? 'guess' : 'ahead', { title: ahead.title }) }}</span></Button>
      <Button v-if="server" size="small" kind="quiet" :title="t('atOnceWhy', atOnce)" @click="change">{{ t('atOnce', atOnce) }}</Button>
    </template>
    <span v-if="trouble" class="trouble caption" :title="trouble">{{ trouble }}</span>
  </div>
</template>

<style scoped>
.at-work {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4) var(--space-8);
  min-height: var(--control-small);
  color: var(--color-text-muted);
}

.at-work > * {
  flex: none;
}

.at-work > .ahead {
  flex: 0 1 auto;
  min-width: 0;
}

/* On a line of its own if there is no room beside the others. A server can say a lot. */
.at-work > .trouble {
  display: -webkit-box;
  flex: 1 1 240px;
  overflow: hidden;
  color: var(--color-text);
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}
</style>
