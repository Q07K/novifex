<script setup>
// The work that was handed over from a chat: what it does, the model that really runs, why that one, and its report.
// It is one line until it is opened, because the room above the message box belongs to the chat.
import { Bot, ChevronRight, CircleStop, MessageCirclePlus } from '../ui/icons.js'
import { computed, onUnmounted, reactive, ref } from 'vue'
import { ask, on } from '../engine.js'
import { open as show } from '../layout/layout.js'
import { attempt, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { ICONS, phase, reportPiece, stop, t as common, TONES } from './helpers.js'
import { reportIn } from './rows.js'

const props = defineProps({ chat: { type: String, required: true }, expanded: Boolean })
const open = ref(props.expanded)
/** The report of a helper, as a piece for the message box. */
const emit = defineEmits(['report'])
const t = words({
  en: {
    title: 'Sub-agents',
    hand: 'picked by you',
    folder: 'set for this folder',
    person: 'set for all folders',
    missing: 'the model you set is not on its server now, so it has the one of the chat',
    same: 'same as the chat',
    full: '{n}% of the context used',
  },
  ko: {
    title: '서브에이전트',
    hand: '직접 고름',
    folder: '이 폴더에서 정함',
    person: '모든 폴더에서 정함',
    missing: '정해 둔 모델이 지금 서버에 없어 채팅의 모델을 씀',
    same: '채팅과 같음',
    full: '컨텍스트 {n}% 사용',
  },
})
const helpers = computed(() => Object.values(state.cards).filter((card) => card.kind === 'agent' && card.parent === props.chat).sort((a, b) => b.changed - a.changed))
/** What matters most while the list is closed. */
const all = computed(() => ['asking', 'working'].find((name) => helpers.value.some((card) => phase(card) === name)) ?? phase(helpers.value[0]))

const full = reactive({})
onUnmounted(on('chat.meter', ({ chat, meter }) => (full[chat] = meter.window ? Math.round((meter.used / meter.window) * 100) : 0)))

const bring = (card) => attempt(async () => {
  const text = reportIn((await ask('chat', 'open', { chat: card.id })).items)
  if (!text) throw Error(common('noReport'))
  emit('report', reportPiece(card, text))
})
</script>

<template>
  <section v-if="helpers.length" class="helpers" :aria-label="t('title')">
    <button type="button" class="row" :aria-expanded="open" @click="open = !open">
      <Bot :size="16" aria-hidden="true" />
      <span class="numbers">{{ t('title') }} {{ helpers.length }}</span>
      <span class="clip muted">{{ open ? '' : helpers[0].title }}</span>
      <Badge :tone="TONES[all]" :icon="ICONS[all]">{{ common(all) }}</Badge>
      <ChevronRight class="chevron" :class="{ open }" :size="16" aria-hidden="true" />
    </button>
    <ul v-if="open">
      <li v-for="card in helpers" :key="card.id">
        <button type="button" class="row" @click="show({ pane: 'chat', chat: card.id }, { where: 'side' })">
          <span class="what">
            <span class="clip" :title="card.title">{{ card.title }}</span>
            <span class="muted caption">{{ card.model }} · {{ t(card.chosen ?? 'same') }}<template v-if="full[card.id]"> · {{ t('full', { n: full[card.id] }) }}</template></span>
          </span>
          <Badge :tone="TONES[phase(card)]" :icon="ICONS[phase(card)]">{{ common(phase(card)) }}</Badge>
        </button>
        <Button v-if="phase(card) === 'working'" kind="quiet" size="small" :icon="CircleStop" :label="common('stop')" @click="stop(card)" />
        <Button v-else-if="phase(card) === 'idle'" kind="quiet" size="small" :icon="MessageCirclePlus" :label="common('report')" @click="bring(card)" />
        <span v-else class="gap" />
      </li>
    </ul>
  </section>
</template>

<style scoped>
.helpers {
  min-width: 0;
}

.row > * {
  flex: none;
}

.row > .clip {
  flex: 0 1 auto;
}

.row > .badge {
  margin-inline-start: auto;
}

.chevron {
  color: var(--color-text-muted);
  transition: rotate var(--duration-fast) var(--ease-out);
}

.chevron.open {
  rotate: 90deg;
}

ul {
  max-height: 160px;
  padding-block: 0;
  overflow: auto;
  padding-inline-start: var(--space-24);
  list-style: none;
}

li {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding-inline-end: var(--space-4);
}

li > .row {
  flex: 1;
  min-width: 0;
}

.row > .what {
  display: grid;
  flex: 1;
  min-width: 0;
  padding-block: var(--space-4);
}

.gap {
  width: var(--control-small);
}
</style>
