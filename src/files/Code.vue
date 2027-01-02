<script>
/** Where the person was in each file, for coming back to it: {line, y, top}, the line at the top and how far it is from there. */
const places = new Map()
</script>

<script setup>
// The lines of a text file. Nothing here changes it, but lines can be chosen and get a comment, as in the review.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowReactive, shallowRef, useTemplateRef, watch } from 'vue'
import Comment from '../review/Comment.vue'
import { codeColours, colourLines } from './colours.js'
import Find from './Find.vue'
import { findIn, findLines, linesOf, placeOf, widest } from './lines.js'
import Part from './Part.vue'
import { t } from './texts.js'

const props = defineProps({
  /** One file has one component. Another one needs a new one. */
  path: { type: String, required: true },
  /** The name of the file among those of all folders. */
  place: { type: String, required: true },
  text: { type: String, required: true },
  wrap: Boolean,
  /** {line}: where to go. A new object goes there again. */
  goal: { type: Object, default: null },
  /** {id, note, text, first, last, head, tail}, see placeOf in lines.js. */
  comments: { type: Array, required: true },
})
const emit = defineEmits(['add', 'drop'])
/** The comment being written, or null. */
const writing = defineModel('writing', { type: Object, default: null })

const PART = 50
const box = useTemplateRef('box')
const all = useTemplateRef('all')
const lines = computed(() => linesOf(props.text))
const parts = computed(() => Array.from({ length: Math.ceil(lines.value.length / PART) }, (_, n) => lines.value.slice(n * PART, (n + 1) * PART)))
const partOf = (line) => Math.floor((line - 1) / PART)
const startOf = (part) => part * PART + 1
const digits = computed(() => Math.max(2, String(lines.value.length).length))
const longest = computed(() => widest(lines.value).slice(0, 5000))

/** The colours come after the text, because a long file takes a moment. */
const colours = shallowRef(null)
watch(lines, async (now) => {
  const found = await colourLines(props.path, now.join('\n')).catch(() => null)
  if (now === lines.value) colours.value = found
}, { immediate: true })
const coloursOf = computed(() => parts.value.map((_, n) => colours.value?.slice(n * PART, (n + 1) * PART) ?? null))

// Parts that were near the screen once. They stay as they are, or a selection that begins in one would be lost.
const near = shallowReactive(new Set([1]))
let watcher
const vNear = {
  mounted(element) {
    watcher ??= new IntersectionObserver((all) => all.forEach(({ isIntersecting, target }) => isIntersecting && near.add(Number(target.dataset.start))), { root: box.value, rootMargin: '1000px 0px' })
    watcher.observe(element)
  },
  unmounted: (element) => watcher.unobserve(element),
}
onBeforeUnmount(() => watcher?.disconnect())

const lineAt = (n) => box.value?.querySelector(`[data-n="${n}"]`)
const rowOf = (node) => (node?.nodeType === Node.TEXT_NODE ? node.parentElement : node)?.closest?.('.line')
const numberOf = (node) => Number(rowOf(node)?.dataset.n ?? 0)

/** The chosen lines: from `fixed` to `moving`, whichever is first. */
const chosen = ref(null)
const from = computed(() => (chosen.value ? Math.min(chosen.value.fixed, chosen.value.moving) : 0))
const to = computed(() => (chosen.value ? Math.max(chosen.value.fixed, chosen.value.moving) : 0))
const chosenIn = (part) => (to.value > part * PART && from.value <= (part + 1) * PART ? { from: from.value, to: to.value } : {})

async function bringIn(line, block) {
  near.add(startOf(partOf(line)))
  await nextTick()
  lineAt(line)?.scrollIntoView({ block, inline: 'nearest' })
}
async function choose(line, more = false, block = 'nearest') {
  chosen.value = { fixed: more ? chosen.value.fixed : line, moving: line }
  await bringIn(line, block)
}
async function goTo({ line }) {
  if (!line || !lines.value.length) return
  // It may be in the part that is cut off. Marking another line would be wrong.
  if (line > lines.value.length) return void (box.value.scrollTop = box.value.scrollHeight)
  await choose(line, false, 'center')
  // The parts on the way there have their real height only now.
  requestAnimationFrame(() => bringIn(line, 'center'))
}
watch(() => props.goal, (goal) => goal && goTo(goal))
onMounted(() => {
  if (props.goal?.line) goTo(props.goal)
  else comeBack(places.get(props.place))
})
onBeforeUnmount(() => {
  const line = topLine()
  places.set(props.place, { line, y: line && lineAt(line).getBoundingClientRect().top - box.value.getBoundingClientRect().top, top: box.value.scrollTop })
})
/** The line and not the pixels, because parts that were never drawn have only a guessed height. */
async function comeBack({ line = 0, y = 0, top = 0 } = {}) {
  if (!line || line > lines.value.length) return void (box.value.scrollTop = top)
  near.add(startOf(partOf(line)))
  await nextTick()
  // The browser lays a part out only when it is told to go there, and the parts around it one frame later.
  let frames = 4
  const settle = () => {
    if (!box.value || chosen.value) return
    if (--frames > 1) lineAt(line).scrollIntoView({ block: 'start' })
    else box.value.scrollTop += lineAt(line).getBoundingClientRect().top - box.value.getBoundingClientRect().top - y
    if (frames) requestAnimationFrame(settle)
  }
  settle()
}

/** The line at the top of the screen, or 0. */
function topLine() {
  const { left, top } = box.value.getBoundingClientRect()
  return numberOf(document.elementFromPoint(left + 16, top + 4))
}
// The file has changed. The line at the top stays there, also if others above it came or went.
watch(lines, async (now, before) => {
  const top = topLine()
  const was = top && lineAt(top).getBoundingClientRect().top
  const moved = top && findLines(now, placeOf(before, top, top))
  if (chosen.value) {
    const first = to.value <= before.length ? findLines(now, placeOf(before, from.value, to.value)) : 0
    const by = first - from.value
    chosen.value = first ? { fixed: chosen.value.fixed + by, moving: chosen.value.moving + by } : null
  }
  if (!moved || moved === top) return
  near.add(startOf(partOf(moved)))
  await nextTick()
  box.value.scrollTop += lineAt(moved).getBoundingClientRect().top - was
})

/** Comments by the number of the line they stand under. Those whose lines are gone are under 0. */
const notes = computed(() => {
  const all = props.comments.filter(({ id }) => id !== writing.value?.id)
  if (writing.value) all.push(writing.value)
  const byLine = {}
  for (const item of all) {
    const first = findLines(lines.value, item)
    ;(byLine[first && first + item.last - item.first] ??= []).push(item)
  }
  return byLine
})
const NONE = {}
function notesOf(part) {
  const inside = Object.entries(notes.value).filter(([line]) => line > part * PART && line <= (part + 1) * PART)
  return inside.length ? Object.fromEntries(inside) : NONE
}

let dragging = false
function down(event) {
  const line = numberOf(event.target)
  if (!line || event.button || event.target.closest('button')) return
  chosen.value = event.shiftKey && chosen.value ? { ...chosen.value, moving: line } : { fixed: line, moving: line }
  dragging = Boolean(event.target.closest('.number'))
  // Otherwise the browser selects text.
  if (event.shiftKey) event.preventDefault()
}
function over(event) {
  // The button may have been let go outside.
  dragging &&= event.buttons === 1
  const line = dragging && numberOf(event.target)
  if (line) chosen.value = { ...chosen.value, moving: line }
}
function up(event) {
  if (dragging) write(event.shiftKey)
  dragging = false
  const text = getSelection()
  if (text.isCollapsed) return
  const [a, b] = [text.anchorNode, text.focusNode].map((node) => (box.value.contains(node) ? numberOf(node) : 0))
  if (a && b) chosen.value = { fixed: a, moving: b }
}

/** Opens a comment on the chosen lines. One that was begun is not lost: it is about these lines now, or it is finished. */
function write(more = false) {
  if (!chosen.value) return
  const old = writing.value?.id === 'new' ? writing.value : null
  if (writing.value?.note.trim() && !(more && old)) save()
  const [first, last] = [from.value, to.value]
  writing.value = { id: 'new', note: (more && old?.note) || '', text: lines.value.slice(first - 1, last).join('\n'), ...placeOf(lines.value, first, last) }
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

function key(event) {
  if (event.target !== box.value) return
  // Otherwise the browser selects the whole window.
  if (event.ctrlKey && event.code === 'KeyA') {
    getSelection().selectAllChildren(all.value)
    return event.preventDefault()
  }
  if (event.ctrlKey || event.altKey || event.metaKey) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (step) {
    const line = chosen.value ? chosen.value.moving + step : topLine() || 1
    if (lines.value[line - 1] !== undefined) choose(line, event.shiftKey && Boolean(chosen.value))
  } else if (event.key === 'Enter' && chosen.value) write()
  else if (event.key === 'Escape' && chosen.value) chosen.value = null
  else return
  event.preventDefault()
}
/** Only what is in the file is copied. The comments between the lines would leave empty ones. */
function copy(event) {
  const selection = getSelection()
  if (selection.isCollapsed || event.target.closest('.under') || !all.value.contains(selection.getRangeAt(0).commonAncestorContainer)) return
  const part = selection.getRangeAt(0).cloneContents()
  part.querySelectorAll('.under, .ask, .long').forEach((element) => element.remove())
  event.clipboardData.setData('text/plain', part.textContent)
  event.preventDefault()
}
const spoken = computed(() => (chosen.value ? t('spoken', { n: chosen.value.moving, text: lines.value[chosen.value.moving - 1]?.slice(0, 300) }) : ''))

// Finding words
const MOST = 10_000
/** The height of the bar with its edges. */
const BAR = 56
const finder = useTemplateRef('finder')
const finding = ref(false)
const words = ref('')
const hits = computed(() => (finding.value ? findIn(lines.value, words.value, MOST) : []))
const hitAt = ref(0)
const hit = computed(() => hits.value[hitAt.value])
const hitsOf = computed(() => {
  const all = []
  for (const one of hits.value) ((all[partOf(one.line)] ??= {})[one.line] ??= []).push(one)
  return all
})
const hitIn = (part) => (hit.value && partOf(hit.value.line) === part ? hit.value : null)
async function showHit() {
  if (!hit.value) return
  near.add(startOf(partOf(hit.value.line)))
  await nextTick()
  const mark = box.value.querySelector('.now')
  const [a, b] = [mark, box.value].map((element) => element.getBoundingClientRect())
  const isSeen = a.top >= b.top + BAR && a.bottom <= b.bottom
  mark.scrollIntoView({ block: isSeen ? 'nearest' : 'center', inline: 'nearest' })
}
// The bar gets room above the first line, and what is on the screen stays where it is.
watch(finding, (on) => (box.value.scrollTop += on ? BAR : -BAR), { flush: 'post' })
/** The first hit from the top of the screen on. */
function hitFromHere() {
  const top = topLine()
  hitAt.value = Math.max(0, hits.value.findIndex(({ line }) => line >= top))
  showHit()
}
watch(words, hitFromHere)
watch(hits, ({ length }) => (hitAt.value = Math.min(hitAt.value, Math.max(0, length - 1))))
function step(by) {
  const { length } = hits.value
  if (!length) return
  hitAt.value = (hitAt.value + by + length) % length
  showHit()
}
function endFind() {
  const { line } = hit.value ?? {}
  finding.value = false
  if (line) chosen.value = { fixed: line, moving: line }
  box.value.focus({ preventScroll: true })
}
function find() {
  const text = String(getSelection())
  if (text && !text.includes('\n') && box.value.contains(getSelection().anchorNode)) words.value = text
  if (finding.value) return finder.value.focus()
  finding.value = true
  hitFromHere()
}
/** For keys that work in the whole pane. */
function findNext(by) {
  if (finding.value) step(by)
  else find()
}
defineExpose({ find, findNext, focus: () => box.value.focus({ preventScroll: true }) })
</script>

<template>
  <div class="code" :class="{ wrap, finding }" :style="[codeColours, { '--digits': digits }]">
    <Find v-if="finding" ref="finder" v-model="words" :count="hits.length" :place="hitAt" :more="hits.length === MOST" @step="step" @close="endFind" />
    <div ref="box" class="box fills" tabindex="0" data-keyboard role="group" :aria-label="t('code')" @mousedown="down" @mouseover="over" @mouseup="up" @keydown="key" @copy="copy">
      <Comment v-for="item in notes[0]" :key="item.id" v-model:note="item.note" lost :item="item" :open="item.id === writing?.id" @save="save" @cancel="close" @edit="writing = { ...item }" @drop="emit('drop', item.id)" />
      <p v-if="!lines.length" class="muted blank">{{ t('blank') }}</p>
      <div ref="all" class="all" :data-longest="longest">
        <Part v-for="(part, n) in parts" :key="n" v-near :data-start="startOf(n)" :lines="part" :colours="coloursOf[n]" :start="startOf(n)" :near="near" v-bind="chosenIn(n)" :hits="hitsOf[n]" :hit="hitIn(n)" :notes="notesOf(n)" @comment="write()">
          <template #default="{ item }">
            <Comment v-model:note="item.note" :item="item" :open="item.id === writing?.id" @save="save" @cancel="close" @edit="writing = { ...item }" @drop="emit('drop', item.id)" />
          </template>
        </Part>
      </div>
      <slot />
      <p class="unseen" aria-live="polite">{{ spoken }}</p>
    </div>
  </div>
</template>

<style scoped>
.code {
  --gutter: calc(var(--digits) * 1ch + var(--space-24));
  position: relative;
  min-height: 0;
  height: 100%;
}

.wrap {
  --wrap: pre-wrap;
}

.box {
  container-type: inline-size;
  height: 100%;
  padding-block: var(--space-8) var(--space-64);
  overflow: auto;
  font: var(--text-code);
}

.finding .box {
  padding-block-start: calc(var(--space-8) + 56px);
}

.box:focus-visible {
  outline: none;
}

/* The numbers would lie on an outline of the box itself. A sheet round it shows the focus at its own edge. */
.code:not(.paper > *):has(> .box:focus-visible)::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: 2;
  outline: var(--border-thick) solid var(--color-focus);
  outline-offset: -2px;
  pointer-events: none;
}

.blank {
  padding: var(--space-16);
  font: var(--text-ui);
}

.all {
  width: max-content;
  min-width: 100%;
}

.wrap .all {
  width: auto;
}

/* Lines far away have no width of their own, so the longest one gives it from the start, unseen and not in the text. */
.code:not(.wrap) .all::before {
  content: attr(data-longest);
  display: block;
  height: 0;
  overflow: hidden;
  visibility: hidden;
  padding-inline: calc(var(--gutter) + var(--space-8)) var(--space-16);
  tab-size: 4;
  white-space: pre;
}
</style>
