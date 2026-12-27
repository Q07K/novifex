<script setup>
// The parts as rows, the largest first. Each opens and says what it is for and what is in it.
import { ChevronRight, FileText, Puzzle } from '../ui/icons.js'
import { computed, reactive, ref, useId, watch } from 'vue'
import { rulesCut } from '../chat/texts.js'
import { showFile } from '../files/open.js'
import { open } from '../layout/layout.js'
import Button from '../ui/Button.vue'
import { inOrder } from './parts.js'
import PartRow from './PartRow.vue'
import { aboutOf, nameOf, pieceName, shareOf, short, t } from './texts.js'

const props = defineProps({
  context: { type: Object, required: true },
  card: { type: Object, required: true },
  /** How much of the rules arrived, if not all: { sent, all }. */
  cut: { type: Object, default: null },
  free: { type: Number, default: 0 },
  reserve: { type: Number, default: 0 },
})
const lit = defineModel('lit', { type: String, default: '' })
const id = useId()

const opened = reactive(new Set())
const rows = ref([])
watch(() => props.context.parts, (parts) => {
  rows.value = inOrder(parts, rows.value.map(({ kind }) => kind), opened.size > 0)
}, { immediate: true })
const rest = computed(() => [['reserve', props.reserve], ['free', props.free]].filter(([, tokens]) => tokens > 0))

const turn = (kind) => opened.delete(kind) || opened.add(kind)
const count = ({ kind, items }) => (['rest', 'guide', 'canvas', 'rules'].includes(kind) ? 1 : items.reduce((all, { count }) => all + count, 0))
/** [key, piece] for each, so that they keep their places on the screen while they grow. One reply can use a file twice, so alike ones are counted. */
function keyed(items) {
  const seen = {}
  return items.map((piece) => {
    const key = [piece.name, piece.line, piece.note].join(' ')
    seen[key] = (seen[key] ?? 0) + 1
    return [`${key} ${seen[key]}`, piece]
  })
}

const toChat = (line) => open({ pane: 'chat', chat: props.card.id, line })
const WAYS = {
  rules: [FileText, 'openRules', () => showFile({ folder: props.card.folder, path: 'AGENTS.md', chat: props.card.id })],
  skills: [Puzzle, 'openExtensions', () => extensions()],
  mcp: [Puzzle, 'openExtensions', () => extensions()],
}
const extensions = () => open({ pane: 'extend', folder: props.card.copy_of ?? props.card.folder }, { where: 'side' })

/** Opens a part and goes there. */
function show(kind) {
  opened.add(kind)
  const row = document.getElementById(`${id}-part-${kind}`)
  row?.focus()
  row?.scrollIntoView({ block: 'nearest' })
}
defineExpose({ show })
</script>

<template>
  <ul class="parts" :aria-label="t('parts')" @pointerleave="lit = ''">
    <li v-for="part in rows" :key="part.kind">
      <button
        :id="`${id}-part-${part.kind}`" type="button" class="row" :class="{ lit: part.kind === lit }" :aria-expanded="opened.has(part.kind)"
        @click="turn(part.kind)" @pointerenter="lit = part.kind" @focus="lit = part.kind" @blur="lit = ''"
      >
        <PartRow :kind="part.kind" :name="nameOf(part.kind)" :tokens="part.tokens" :whole="context.window" :count="count(part)" />
        <ChevronRight class="chevron" :class="{ open: opened.has(part.kind) }" :size="16" aria-hidden="true" />
      </button>
      <div v-if="opened.has(part.kind)" class="inside">
        <p class="muted about">{{ aboutOf(part.kind) }}</p>
        <p v-if="part.kind === 'rules' && cut" class="about">{{ rulesCut(cut) }}</p>
        <ul v-if="count(part) > 1 || part.items[0].line !== undefined">
          <li v-for="[key, piece] in keyed(part.items)" :key="key">
            <component :is="piece.line === undefined ? 'div' : 'button'" :type="piece.line === undefined ? null : 'button'" class="piece" :title="piece.line === undefined ? null : t('show')" @click="piece.line !== undefined && toChat(piece.line)">
              <span class="name">{{ pieceName(part.kind, piece) }}</span>
              <span class="clip muted">{{ piece.note || (piece.name && piece.count > 1 ? t('times', { n: piece.count }) : '') }}</span>
              <span class="numbers tokens">{{ short(piece.tokens) }}</span>
              <span v-if="context.window" class="numbers muted share">{{ shareOf(piece.tokens, context.window) }}</span>
            </component>
          </li>
        </ul>
        <Button v-if="WAYS[part.kind]" size="small" :icon="WAYS[part.kind][0]" @click="WAYS[part.kind][2]">{{ t(WAYS[part.kind][1]) }}</Button>
      </div>
    </li>
    <li v-for="[kind, tokens] in rest" :key="kind" class="row still" :title="t(`${kind}About`)" @pointerenter="lit = kind">
      <PartRow :kind="kind" :name="t(kind)" :tokens="tokens" :whole="context.window" />
      <span class="chevron" />
    </li>
  </ul>
</template>

<style scoped>
ul {
  padding: 0;
  list-style: none;
}

.row {
  gap: var(--space-12);
}

.row:hover,
.lit {
  background: var(--color-hover);
}

.still:hover {
  background: transparent;
}

.chevron {
  flex: none;
  width: 16px;
  color: var(--color-text-muted);
  transition: rotate var(--duration-fast) var(--ease-out);
}

.open {
  rotate: 90deg;
}

.inside {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  justify-items: start;
  padding: var(--space-4) 0 var(--space-16) calc(var(--space-8) + 24px);
}

.about {
  max-width: var(--layout-reading);
}

/* The words of the pieces begin where the text above them does, and their ground a little before it. */
.inside > ul {
  width: calc(100% + var(--space-8));
  margin-inline-start: calc(-1 * var(--space-8));
}

/* The numbers stand below those of the rows. */
.piece {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  width: 100%;
  min-height: var(--control-small);
  padding: 0 calc(var(--space-8) + 28px) 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  background: transparent;
  text-align: start;
}

.piece:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

button.piece:hover {
  background: var(--color-hover);
}

button.piece:focus-visible {
  outline-offset: -2px;
}

.name,
.tokens,
.share {
  flex: none;
}

.piece > .clip {
  flex: 1;
}

.tokens,
.share {
  text-align: end;
}

.share {
  min-width: 48px;
}
</style>
