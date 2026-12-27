<script setup>
// A helper that the person sent off, in the place of the chat where they did, and later the first lines of its report.
import { Bot, CircleStop, MessageCirclePlus } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { fromEngine } from '../engine-words.js'
import { state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import { ICONS, phase, reportPiece, stop, t, TONES } from './helpers.js'
import Markdown from './Markdown.vue'
import { reportIn } from './rows.js'
import { t as chatText } from './texts.js'

const props = defineProps({ row: { type: Object, required: true } })
const chat = inject('chat')
const card = computed(() => state.cards[props.row.id])
const items = computed(() => state.chats[props.row.id]?.items ?? [])
const now = computed(() => phase(card.value))
const text = computed(() => (now.value === 'idle' ? reportIn(items.value) : ''))
/** Why there is no report. */
const problem = computed(() => (now.value === 'failed' ? fromEngine(items.value.at(-1)?.what.failed?.reason) : now.value === 'idle' && !text.value ? t('noReport') : ''))
const isLong = computed(() => text.value.length > 600 || text.value.trim().split('\n').length > 8)
const open = computed(() => chat.opened.has(props.row.key))
</script>

<template>
  <section v-if="card" class="report" :aria-label="card.title">
    <div class="line">
      <button type="button" class="row" :title="card.title" @click="chat.show({ pane: 'chat', chat: card.id })">
        <Bot :size="16" aria-hidden="true" />
        <span class="clip">{{ card.title }}</span>
        <Badge :tone="TONES[now]" :icon="ICONS[now]" role="status">{{ t(now) }}</Badge>
      </button>
      <Button v-if="now === 'working'" kind="quiet" size="small" :icon="CircleStop" :label="t('stop')" @click="stop(card)" />
    </div>
    <div v-if="text" class="text" :class="{ cut: isLong && !open }"><Markdown :text="text" /></div>
    <p v-if="problem" class="text muted">{{ problem }}</p>
    <div v-if="text" class="below">
      <Button v-if="isLong" class="all" kind="quiet" size="small" :aria-expanded="open" @click="chat.toggle(row.key)">{{ chatText(open ? 'showLess' : 'showAll') }}</Button>
      <Button size="small" :icon="MessageCirclePlus" @click="chat.quote(reportPiece(card, text))">{{ t('report') }}</Button>
      <span class="caption muted">{{ t('reportAbout') }}</span>
    </div>
  </section>
</template>

<style scoped>
.report {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.row {
  flex: 1;
  min-width: 0;
}

.row > * {
  flex: none;
}

.row > .clip {
  flex: 0 1 auto;
}

.text {
  padding-inline-start: var(--space-32);
}

.cut {
  overflow: hidden;
  max-height: calc(8 * var(--space-24));
}

.below {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  padding-inline-start: var(--space-32);
}

.all {
  margin-inline-start: calc(-1 * var(--space-8));
}
</style>
