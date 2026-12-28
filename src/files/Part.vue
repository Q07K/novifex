<script setup>
// Some lines of a file. Far away from the screen they are one plain text, which costs next to nothing and can still be
// selected and copied. Once they come near, every line gets its number and its colours.
import { MessageCirclePlus } from '../ui/icons.js'
import Button from '../ui/Button.vue'
import { withMarks } from './lines.js'
import { t } from './texts.js'

const props = defineProps({
  lines: { type: Array, required: true },
  /** [text, kind] for each line, see colours.js, or null. */
  colours: { type: Array, default: null },
  /** The number of the first line. */
  start: { type: Number, required: true },
  /** The first lines of all parts that were near the screen, a set. Only the part that comes in is drawn anew. */
  near: { type: Object, required: true },
  /** The chosen lines. */
  from: { type: Number, default: 0 },
  to: { type: Number, default: 0 },
  /** { line: [{ from, to }] } of the words that are searched for, and the place among them the person is at. */
  hits: { type: Object, default: null },
  hit: { type: Object, default: null },
  /** { line: comments } */
  notes: { type: Object, required: true },
})
defineEmits(['comment'])

/** The browser takes seconds for a line of a million letters. */
const LONGEST = 5000
const short = (text) => (text.length > LONGEST ? text.slice(0, LONGEST) : text)

/** What the text of a line is made of. */
function made(n) {
  const marks = props.hits?.[props.start + n]
  return [props.lines[n], props.colours?.[n], marks, marks?.includes(props.hit) ? props.hit : null]
}
/** Without Vue, because there are thousands of these, and scrolling must not stop for them. */
function vMade(element, { value, oldValue }) {
  if (oldValue?.every((one, n) => one === value[n])) return
  const [line, colours, marks, hit] = value
  const plain = (line.length <= LONGEST && colours) || [[short(line), '']]
  const parts = marks ? withMarks(plain, marks.map((mark) => (mark === hit ? { ...mark, now: true } : mark))) : plain
  element.replaceChildren(...parts.map(([text, kind, mark]) => (kind || mark ? coloured(text, kind, mark) : text)), '\n')
}
function coloured(text, kind, mark) {
  const element = document.createElement('span')
  element.className = [kind && `is-${kind}`, mark].filter(Boolean).join(' ')
  element.textContent = text
  return element
}
</script>

<template>
  <div class="part" :style="{ '--lines': lines.length }">
    <!-- No space between the tags: it would be part of the text. -->
    <pre v-if="!near.has(start)" class="far">{{ lines.map((line) => `${short(line)}\n`).join('') }}</pre>
    <template v-for="(line, n) in lines" v-else :key="n">
      <div class="line" :class="{ chosen: start + n >= from && start + n <= to }" :data-n="start + n">
        <span class="number" :data-number="start + n" />
        <span v-made="made(n)" class="text" />
        <span v-if="line.length > LONGEST" class="long muted" :class="{ now: hit?.line === start + n && hit.from >= LONGEST }">{{ t('long', { n: (line.length - LONGEST).toLocaleString() }) }}</span>
        <Button v-if="start + n === to" class="ask" size="small" :icon="MessageCirclePlus" @click="$emit('comment')">{{ t('comment') }}</Button>
      </div>
      <div v-if="notes[start + n]" class="under"><slot v-for="item in notes[start + n]" :key="item.id" :item="item" /></div>
    </template>
  </div>
</template>

<style scoped>
/* What is not on the screen is not laid out, and its place is kept. */
.part {
  content-visibility: auto;
  contain-intrinsic-block-size: auto calc(var(--lines) * 20px);
}

.far {
  padding-inline: calc(var(--gutter) + var(--space-8)) var(--space-16);
}

.far,
.text {
  tab-size: 4;
  overflow-wrap: anywhere;
  word-break: normal;
  white-space: var(--wrap, pre);
}

.line {
  position: relative;
  display: flex;
  min-height: 20px;
  scroll-margin-block: var(--space-40);
}

/* The number is not part of the text, so it is never copied or found. */
.number {
  position: sticky;
  inset-inline-start: 0;
  z-index: 1;
  flex: none;
  width: var(--gutter);
  margin-inline-end: var(--space-8);
  padding-inline-end: var(--space-12);
  background: var(--color-canvas);
  color: var(--color-text-muted);
  text-align: end;
  cursor: pointer;
  user-select: none;
}

.number::before {
  content: attr(data-number);
}

.number:hover {
  color: var(--color-text);
  text-decoration: underline;
}

.text {
  min-width: 0;
  padding-inline-end: var(--space-16);
}

.long {
  flex: none;
  padding-inline-end: var(--space-16);
  user-select: none;
}

.chosen,
.chosen > .number {
  background: var(--color-selected);
}

.chosen > .number {
  color: var(--color-text);
  font-weight: var(--weight-semibold);
}

.ask {
  position: sticky;
  inset-inline-end: var(--space-8);
  margin: calc(-1 * var(--space-2)) 0 calc(-1 * var(--space-2)) auto;
}

.ask,
.under {
  user-select: none;
}

.under {
  position: sticky;
  inset-inline-start: 0;
  width: 100cqi;
}

.text :deep(.is-comment) {
  color: var(--code-comment);
}

.text :deep(.is-keyword) {
  color: var(--code-keyword);
}

.text :deep(.is-string) {
  color: var(--code-string);
}

.text :deep(.is-number) {
  color: var(--code-number);
}

.text :deep(.is-title) {
  color: var(--code-title);
}

.text :deep(.is-type) {
  color: var(--code-type);
}

.text :deep(.is-name) {
  color: var(--code-name);
}

.text :deep(.is-meta) {
  color: var(--code-meta);
}

.text :deep(.hit),
.text :deep(.now) {
  border-radius: var(--radius-4);
  background: var(--color-warning-subtle);
  box-shadow: 0 0 0 1px var(--color-border-control);
  color: var(--color-text);
}

/* The numbers cover the left edge, and the bar for finding the top. */
.text :deep(.now),
.long.now {
  scroll-margin: var(--space-64) 96px;
  background: var(--color-text-selection);
  box-shadow: 0 0 0 var(--border-thick) var(--color-accent);
}
</style>
