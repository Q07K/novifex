<script setup>
// One line that is always there: what happens now and for how long, and how full the window is.
import { Clock, LoaderCircle, TriangleAlert } from '../ui/icons.js'
import { computed } from 'vue'
import { open } from '../layout/layout.js'
import { savedServer, toAtOnce } from '../models/check.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import { aheadOf } from './others.js'
import { useStatus } from './status.js'
import { t } from './texts.js'

const props = defineProps({ view: { type: Object, required: true }, hint: { type: String, default: '' } })
const { working, text, time, trouble } = useStatus(() => props.view)
const ahead = computed(() => (props.view.card.state === 'in_line' ? aheadOf(props.view.card, Object.values(state.cards)) : null))
/** One that tries again or works in another program may have given its turn away. */
const guess = computed(() => ['retrying', 'elsewhere'].includes(ahead.value?.state))
/** The server it waits for, if its settings can be changed. */
const server = computed(() => (props.view.card.state === 'in_line' ? savedServer(props.view.card.server) : null))
const atOnce = computed(() => ({ n: server.value?.at_once ?? 1 }))
function change() {
  toAtOnce.value = server.value.address
  open({ pane: 'settings', page: 'servers' })
}
</script>

<template>
  <div class="status caption">
    <template v-if="working">
      <TriangleAlert v-if="view.card.state === 'asking'" :size="16" aria-hidden="true" />
      <Clock v-else-if="view.card.state === 'in_line'" :size="16" aria-hidden="true" />
      <LoaderCircle v-else class="turning" :size="16" aria-hidden="true" />
      <span class="now" role="status">{{ text }}</span>
      <span class="muted numbers">{{ time }}</span>
      <Button v-if="ahead" class="ahead" size="small" :title="t(guess ? 'openGuess' : 'openAhead', { title: ahead.title })" @click="open({ pane: 'chat', chat: ahead.id })"><span class="clip">{{ t(guess ? 'guess' : 'ahead', { title: ahead.title }) }}</span></Button>
      <Button v-if="server" size="small" kind="quiet" :title="t('atOnceWhy', atOnce)" @click="change">{{ t('atOnce', atOnce) }}</Button>
    </template>
    <span class="hint" :class="trouble ? 'trouble' : 'clip muted'" role="status" :title="trouble">{{ hint || trouble }}</span>
  </div>
</template>

<style scoped>
.status {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-small);
  padding-inline-start: var(--space-4);
}

.status > :not(.hint) {
  flex: none;
}

/* The words of a server can be long. */
.status > .now {
  display: -webkit-box;
  flex: 0 1 auto;
  overflow: hidden;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}

.status > .ahead {
  flex: 0 1 auto;
  min-width: 0;
}

.hint {
  flex: 1;
}

/* On a line of its own if there is no room beside the others. A server can say a lot. */
.trouble {
  display: -webkit-box;
  flex-basis: 240px;
  overflow: hidden;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}

.hint + * {
  margin-inline-start: auto;
}

.turning {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}
</style>
