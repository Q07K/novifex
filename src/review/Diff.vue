<script setup>
// The changed lines of one file. A line or several can be chosen with the mouse or the arrow keys and get a comment.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { words } from '../words.js'
import Comment from './Comment.vue'
import Lines from './Lines.vue'
import { asText, blocksOf, find, rowsOf, spotOf } from './rows.js'

const props = defineProps({ change: { type: Object, required: true }, comments: { type: Array, required: true } })
const emit = defineEmits(['add', 'drop'])
/** The comment being written: {id, note, text, spot, first}, or null. */
const writing = defineModel('writing', { type: Object, default: null })
const scroll = defineModel('scroll', { type: Number, default: 0 })
const t = words({
  en: { lines: 'Changed lines. Choose lines with the arrow keys and press Enter to comment.', line: 'Line {n}: {text}' },
  ko: { lines: '바뀐 줄. 화살표 키로 줄을 고르고 Enter를 누르면 댓글을 답니다.', line: '{n}번째 줄: {text}' },
})

const PART = 200
const box = useTemplateRef('box')
const rows = shallowRef(rowsOf(props.change))
const parts = computed(() => Array.from({ length: Math.ceil(rows.value.length / PART) }, (_, n) => rows.value.slice(n * PART, (n + 1) * PART)))
const digits = computed(() => String(rows.value.findLast((row) => row.now)?.now ?? 1).length)
const blocks = computed(() => blocksOf(rows.value))
/** The chosen rows: from `fixed` to `moving`, whichever is first. */
const chosen = ref(null)
const from = computed(() => (chosen.value ? Math.min(chosen.value.fixed, chosen.value.moving) : -1))
const to = computed(() => (chosen.value ? Math.max(chosen.value.fixed, chosen.value.moving) : -1))

/** Comments by the row they stand under. Those whose line is gone are under -1. */
const notes = computed(() => {
  const all = props.comments.filter((item) => item.id !== writing.value?.id)
  if (writing.value) all.push(writing.value)
  const byRow = {}
  for (const item of all) {
    const row = find(rows.value, item.spot)
    ;(byRow[row] ??= []).push(item)
  }
  return byRow
})
const NONE = {}
const notesOf = (part) => {
  const inside = Object.entries(notes.value).filter(([row]) => row >= part * PART && row < (part + 1) * PART)
  return inside.length ? Object.fromEntries(inside) : NONE
}
const clipped = (part) => (to.value >= part * PART && from.value < (part + 1) * PART ? { from: from.value, to: to.value } : {})

const line = (n) => box.value?.querySelector(`[data-n="${n}"]`)
const rowOf = (node) => (node?.nodeType === Node.TEXT_NODE ? node.parentElement : node)?.closest?.('.line')

watch(() => props.change, async (change, before) => {
  const { left, top } = box.value.getBoundingClientRect()
  const first = change.path === before.path && rowOf(document.elementFromPoint(left + 40, top + 4))
  const spot = first && spotOf(rows.value[first.dataset.n])
  const was = first && first.getBoundingClientRect().top
  const spots = chosen.value && [chosen.value.fixed, chosen.value.moving].map((n) => spotOf(rows.value[n]))
  rows.value = rowsOf(change)
  const [fixed, moving] = (spot && spots ? spots : []).map((s) => find(rows.value, s))
  chosen.value = fixed >= 0 && moving >= 0 ? { fixed, moving } : null
  await nextTick()
  // The line at the top stays at the top, also if lines above it came or went.
  const now = spot && line(find(rows.value, spot))
  if (now) box.value.scrollTop += now.getBoundingClientRect().top - was
  else if (!spot) box.value.scrollTop = 0
})
onMounted(() => (box.value.scrollTop = scroll.value))
onBeforeUnmount(() => (scroll.value = box.value.scrollTop))

let dragging = false
function down(event) {
  const n = Number(rowOf(event.target)?.dataset.n ?? -1)
  if (n < 0 || event.button || event.target.closest('button')) return
  chosen.value = event.shiftKey && chosen.value ? { ...chosen.value, moving: n } : { fixed: n, moving: n }
  dragging = !!event.target.closest('.gutter')
  // Otherwise the browser selects text.
  if (event.shiftKey) event.preventDefault()
}
function over(event) {
  // The button may have been let go outside.
  dragging &&= event.buttons === 1
  const n = dragging && rowOf(event.target)?.dataset.n
  if (n) chosen.value = { ...chosen.value, moving: Number(n) }
}
function up() {
  if (dragging) write()
  dragging = false
  const text = getSelection()
  if (text.isCollapsed) return
  const [a, b] = [text.anchorNode, text.focusNode].map((node) => box.value.contains(node) && rowOf(node))
  if (a && b) chosen.value = { fixed: Number(a.dataset.n), moving: Number(b.dataset.n) }
}

/** Opens a comment on the chosen lines. One that has been started is not lost. */
function write() {
  if (!chosen.value) return
  if (writing.value?.note.trim()) save()
  const lines = rows.value.slice(from.value, to.value + 1).filter((row) => !row.gap)
  writing.value = { id: 'new', path: props.change.path, note: '', text: asText(lines), spot: spotOf(lines.at(-1)), first: lines[0].now, last: lines.at(-1).now }
}
function save() {
  if (!writing.value.note.trim()) return
  emit('add', writing.value)
  close()
}
function close() {
  writing.value = null
  box.value?.focus({ preventScroll: true })
}

function choose(n, more = false, block = 'nearest') {
  chosen.value = { fixed: more ? chosen.value.fixed : n, moving: n }
  nextTick(() => line(n)?.scrollIntoView({ block }))
}

function key(event) {
  if (event.target !== box.value) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step) {
    event.preventDefault()
    let n = chosen.value ? chosen.value.moving : (blocks.value[0]?.from ?? 0) - step
    do n += step
    while (rows.value[n]?.gap)
    if (rows.value[n]) choose(n, event.shiftKey && !!chosen.value)
  } else if (event.key === 'Enter' && chosen.value) {
    event.preventDefault()
    write()
  } else if (event.key === 'Escape') chosen.value = null
}

/** Goes to the next or the previous place that changed. Returns false if there is none in this file. */
function go(step) {
  const all = step > 0 ? blocks.value : blocks.value.toReversed()
  const block = all.find((b) => (step > 0 ? b.from > (chosen.value ? to.value : -1) : b.to < (chosen.value ? from.value : Infinity)))
  if (!block) return false
  chosen.value = { fixed: block.to, moving: block.from }
  nextTick(() => line(block.from)?.scrollIntoView({ block: block.to - block.from > 10 ? 'start' : 'center' }))
  box.value.focus({ preventScroll: true })
  return true
}
defineExpose({ go, focus: () => box.value.focus({ preventScroll: true }) })

const spoken = computed(() => {
  const row = rows.value[chosen.value?.moving]
  return row && !row.gap ? t('line', { n: row.now, text: `${row.sign} ${row.text}` }) : ''
})
</script>

<template>
  <div ref="box" class="diff" tabindex="0" role="group" :aria-label="t('lines')" :style="{ '--digits': Math.max(digits, 2) }" @mousedown="down" @mouseover="over" @mouseup="up" @keydown="key">
    <Comment v-for="item in notes[-1]" :key="item.id" v-model:note="item.note" lost :item="item" :open="item.id === writing?.id" @save="save" @cancel="close" @edit="writing = { ...item }" @drop="emit('drop', item.id)" />
    <Lines v-for="(part, n) in parts" :key="n" :rows="part" :start="n * PART" v-bind="clipped(n)" :notes="notesOf(n)" @comment="write">
      <template #default="{ item }">
        <Comment v-model:note="item.note" :item="item" :open="item.id === writing?.id" @save="save" @cancel="close" @edit="writing = { ...item }" @drop="emit('drop', item.id)" />
      </template>
    </Lines>
    <p class="unseen" aria-live="polite">{{ spoken }}</p>
  </div>
</template>

<style scoped>
.diff {
  position: relative;
  min-height: 0;
  /* Room for the frame that shows the focus, because the coloured lines would cover it. */
  margin: var(--border-thick);
  padding-block: var(--space-8) var(--space-64);
  overflow: auto;
  font: var(--text-code);
}

.diff:focus-visible {
  outline-offset: 0;
}
</style>
