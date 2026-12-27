<script setup>
// Everything about the context of one chat: how full it is, what fills it and why, and what happens to it next.
import { ChartPie, OctagonX } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'
import { lookOf } from '../layout/states.js'
import { short as addressOf } from '../models/address.js'
import { hold, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Pane from '../ui/Pane.vue'
import Bar from './Bar.vue'
import { barOf } from './parts.js'
import Parts from './Parts.vue'
import { useContext } from './reading.js'
import { programOf, shareOf, short, t } from './texts.js'
import Total from './Total.vue'

const props = defineProps({ at: { type: Object, required: true } })
const view = computed(() => state.chats[props.at.chat])
const card = computed(() => view.value?.card ?? state.cards[props.at.chat])
const { context, problem, read } = useContext(() => props.at.chat)

let held
watch(() => props.at.chat, (chat) => {
  held?.release()
  held = hold(chat)
  held.ready.catch(() => {})
}, { immediate: true })
onBeforeUnmount(() => held.release())
/** Most of it is there before anyone can read a word about waiting. */
const slow = ref(false)
const timer = setTimeout(() => (slow.value = true), 300)
onBeforeUnmount(() => clearTimeout(timer))

const guest = computed(() => card.value?.guest)
/** Who has this context. */
const whose = computed(() => [card.value.model, guest.value ? programOf(guest.value) : addressOf(card.value.server)].filter(Boolean).join(' · '))
const bar = computed(() => barOf(context.value))
const cut = computed(() => view.value?.items.findLast(({ what }) => what.rules_cut)?.what.rules_cut)
/** What the numbers are, said once. */
const about = computed(() => [context.value.counted ? 'fitted' : 'guessed', 'unit', !context.value.window && context.value.counted && 'noWindow'].filter(Boolean).map((name) => t(name)).join(' '))
const percent = (tokens) => Math.round((100 * tokens) / context.value.window)
const freed = (name) => {
  const { count, tokens } = context.value[name]
  return count ? t(count === 1 ? `${name}One` : name, { n: count, tokens: short(tokens) }) : ''
}

// The bar and the rows light up each other, and the short view above the message box leads to a part.
const lit = ref('')
const parts = useTemplateRef('parts')
watch([parts, () => props.at], ([there, { part }]) => {
  if (!there || !part) return
  // It counts once, not again when the tab comes back.
  delete props.at.part
  nextTick(() => there.show(part))
})
</script>

<template>
  <Pane :title="card?.title ? `${t('title')} · ${card.title}` : t('title')" :aria-busy="!context && !problem">
    <template #title>
      <template v-if="card">
        <!-- What it is, not how it stands: the numbers below are about its last request. -->
        <component :is="lookOf({ kind: card.kind }).icon" :size="16" aria-hidden="true" />
        <span class="main clip" :title="card.title">{{ card.title }}</span>
        <span class="more clip" :title="whose">{{ whose }}</span>
      </template>
    </template>
    <Empty v-if="guest && !view?.meter.used" :icon="ChartPie" :title="t('early')" :text="t('guestEarly', { name: programOf(guest) })" />
    <div v-else-if="guest" class="all">
      <Total :context="view.meter" />
      <p class="reading">{{ t('guest', { name: programOf(guest) }) }}</p>
      <p class="muted reading">{{ t('unit') }}</p>
    </div>
    <template v-else-if="!context">
      <Empty v-if="problem" :icon="OctagonX" :title="t('failed')" :text="problem"><Button @click="read">{{ t('again') }}</Button></Empty>
      <p v-else-if="slow" class="muted waiting" role="status">{{ t('loading') }}</p>
    </template>
    <Empty v-else-if="!context.parts.length" :icon="ChartPie" :title="t('early')" :text="t('earlyText')" />
    <div v-else class="all">
      <Banner v-if="problem" tone="warning" :text="t('old', { why: problem })"><Button @click="read">{{ t('again') }}</Button></Banner>
      <section>
        <Total :context="context" :guess="!context.counted" />
        <Bar v-model:lit="lit" :context="context" named @choose="(kind) => parts.show(kind)" />
        <p class="muted reading">{{ about }}</p>
      </section>
      <Parts ref="parts" v-model:lit="lit" :context="context" :card="card" :cut="cut" :free="context.window ? bar.free : 0" :reserve="bar.reserve.tokens" />
      <section v-if="context.counted" class="next">
        <h3>{{ t('coming') }}</h3>
        <p class="numbers">{{ context.coming ? t('about', { used: short(context.coming) }) : t('comingNone') }} <span v-if="context.coming" class="muted">{{ t('comingAbout') }}</span></p>
        <h3>{{ t('cached') }}</h3>
        <p class="numbers">
          <template v-if="context.cached">{{ t('tokens', { used: short(context.cached) }) }} <span class="muted">{{ t('cachedAbout', { share: shareOf(Math.min(context.cached, context.prompt), context.prompt) }) }}</span></template>
          <template v-else>{{ t('cachedNone') }}</template>
        </p>
        <h3>{{ t('tidied') }}</h3>
        <p class="numbers">
          <template v-if="freed('cleared') || freed('summed')">{{ freed('cleared') }} {{ freed('summed') }} <span class="muted">{{ t('stays') }}</span></template>
          <template v-else>{{ t('tidiedNone') }}</template>
        </p>
        <template v-if="context.sums_at">
          <h3>{{ t('room') }}</h3>
          <p class="numbers">{{ t('roomAbout', { clears: percent(context.clears_at), sums: percent(context.sums_at) }) }}</p>
          <p v-if="context.sums_at < context.window * 0.6">{{ t('roomEarly') }}</p>
        </template>
      </section>
    </div>
  </Pane>
</template>

<style scoped>
.all {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-24);
  max-width: 720px;
  padding: var(--space-24);
  container-type: inline-size;
}

section:not(.next) {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

.reading {
  max-width: var(--layout-reading);
}

.waiting {
  padding: var(--space-24);
}

.next {
  display: grid;
  grid-template-columns: 160px minmax(0, 1fr);
  gap: var(--space-16);
  padding-top: var(--space-24);
  border-top: var(--border-thin) solid var(--color-border);
}

.next > p {
  max-width: var(--layout-reading);
}

@container (width < 480px) {
  .next {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
  }

  .next > p {
    margin-bottom: var(--space-12);
  }
}
</style>
