<script setup>
// The messages of a chat. It opens at the end, builds older rows only when someone scrolls to them, follows new text
// while the person is at the end, and stays where it is otherwise.
import { ArrowDown, MessageCircleQuestionMark, Reply as ReplyIcon } from '../ui/icons.js'
import { computed, inject, nextTick, onBeforeUnmount, onMounted, provide, reactive, ref, shallowRef, toRaw, useTemplateRef, watch } from 'vue'
import Box from '../comments/Box.vue'
import { waitingIn } from '../comments/sent.js'
import { fromEngine } from '../engine-words.js'
import { startDrag } from '../pieces.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import AtWork from './AtWork.vue'
import Made from './Made.vue'
import { byCommands, turnsIn, withMade } from './made.js'
import Note from './Note.vue'
import { t as tp } from './pictures.js'
import Reply from './Reply.vue'
import Report from './Report.vue'
import { busyIn, hasPictures, isEmpty, isReply, ownStart, toRows, withDraft, withHelpers, workPlace } from './rows.js'
import { quoteOf } from './said.js'
import Said from './Said.vue'
import { useStatus } from './status.js'
import { t } from './texts.js'
import Work from './Work.vue'

const props = defineProps({
  view: { type: Object, required: true },
  /** Shows only what came after the copy of the main chat. */
  own: Boolean,
  working: Boolean,
  /** The helpers that the person sent off: {id, at}, oldest first. */
  helpers: { type: Array, default: () => [] },
})
const emit = defineEmits(['continue'])
const chat = inject('chat')

// Rows. The items are read without their proxies, because there may be thousands.
let old = []
const items = () => {
  const all = toRaw(props.view.items)
  return props.own ? all.slice(ownStart(all)) : all
}
const done = computed(() => {
  const count = props.view.items.length
  const all = items()
  old = toRows(all, old)
  return { rows: old, replies: all.filter(isReply).length, count }
})

// The engine takes the draft away a moment before it sends the finished reply. Until then the draft stays.
const held = shallowRef(null)
watch(() => props.view.draft, (now, before) => {
  if (!before || isEmpty(before) || !isEmpty(now)) return
  const mine = { draft: toRaw(before), count: done.value.count }
  held.value = mine
  setTimeout(() => held.value === mine && (held.value = null), 200)
}, { flush: 'sync' })
const rows = computed(() => {
  const { draft } = props.view
  const isHeld = isEmpty(draft) && held.value?.count === done.value.count
  return withDraft(done.value.rows, isHeld ? held.value.draft : draft, done.value.replies)
})
/** Only for the newest turn, what its commands wrote is still to be found. */
const turns = computed(() => done.value && turnsIn(items(), props.working).filter(({ files, last, line }) => files.length || last || byCommands.get(`${chat.id}-${line}`)?.own.length))
const all = computed(() => withMade(withHelpers(rows.value, props.helpers), turns.value))

const PART = 40
const start = ref(Math.max(0, all.value.length - PART))
const shown = computed(() => all.value.slice(start.value))
watch(() => all.value.length, (length) => {
  // The chat went back to an earlier message.
  if (start.value > Math.max(0, length - PART)) start.value = Math.max(0, length - PART)
})

// Scrolling
const outer = useTemplateRef('outer')
const inner = useTemplateRef('inner')
const atEnd = ref(true)
/** Text that the person selected and where: { text, left, top }. */
const marked = ref(null)
let top = 0
/** How far down it could be scrolled then. */
let far = 0
let adding = false
/** Until when a scroll is the person's. Steps that fold make the page shorter, and then it scrolls by itself. */
let byHand = 0
/** The button of the mouse stays down for as long as somebody drags the scroll bar. */
const hand = ({ buttons }) => (byHand = buttons ? Infinity : performance.now() + 1000)
/** The focus can come from outside by key, and the page scrolls to where it goes. */
const entered = (event) => byHand === Infinity || hand(event)
/** A drag can end outside of the chat, and its end is not always told. */
const letGo = (event) => byHand === Infinity && !event.buttons && hand(event)
const ENDS = ['pointermove', 'pointerup', 'pointercancel']
onMounted(() => ENDS.forEach((name) => addEventListener(name, letGo)))
onBeforeUnmount(() => ENDS.forEach((name) => removeEventListener(name, letGo)))

function toEnd() {
  atEnd.value = true
  // The height of what is inside, as the talk that slides up for a new message makes the page longer for that moment.
  outer.value.scrollTop = inner.value.offsetHeight - outer.value.clientHeight + 1
}

async function older() {
  if (adding || !start.value) return
  adding = true
  const { scrollHeight } = outer.value
  const before = scrollHeight - outer.value.scrollTop
  start.value = Math.max(0, start.value - PART / 2)
  await nextTick()
  if (!outer.value) return
  outer.value.scrollTop = outer.value.scrollHeight - before
  requestAnimationFrame(() => {
    adding = false
    scrolled()
  })
}

function scrolled() {
  // The browser tells the last scroll after the pane is gone.
  if (!outer.value) return
  const { scrollTop, scrollHeight, clientHeight } = outer.value
  const end = scrollHeight - clientHeight
  if (end - scrollTop < 2) atEnd.value = true
  // The search of the browser scrolls without a key or a press in here. But then nothing got shorter.
  else if (scrollTop < top - 1 && (performance.now() < byHand || end >= far)) atEnd.value = false
  top = scrollTop
  far = end
  if (scrollTop < 2 * clientHeight) older()
  if (marked.value) readSelection()
  if (answering.value) answering.value = { ...answering.value, ...placesOf(answering.value) }
}

const watcher = new ResizeObserver(() => {
  if (atEnd.value) toEnd()
  else if (outer.value.scrollTop < 2 * outer.value.clientHeight) older()
})
onMounted(() => {
  watcher.observe(outer.value)
  watcher.observe(inner.value)
  toEnd()
})

// Selected text
let settle

function readSelection() {
  const selection = document.getSelection()
  const text = selection?.toString().trim()
  if (!text || !selection.rangeCount || !inner.value?.contains(selection.getRangeAt(0).commonAncestorContainer)) return (marked.value = null)
  const range = selection.getRangeAt(0).getBoundingClientRect()
  const frame = outer.value.getBoundingClientRect()
  // Scrolled out of sight
  if (range.bottom < frame.top || range.top > frame.bottom) return (marked.value = null)
  const above = range.top - frame.top > 48
  marked.value = {
    text,
    left: Math.min(Math.max(range.left + range.width / 2 - frame.left, 120), frame.width - 120),
    top: above ? range.top - frame.top - 40 : Math.min(range.bottom - frame.top + 8, frame.height - 48),
  }
}
function selected() {
  clearTimeout(settle)
  settle = setTimeout(readSelection, 150)
}
onMounted(() => document.addEventListener('selectionchange', selected))
onBeforeUnmount(() => {
  watcher.disconnect()
  clearTimeout(settle)
  document.removeEventListener('selectionchange', selected)
})

const quoted = (text) => quoteOf(text, t(props.view.card.kind === 'side' ? 'aside' : 'fromChat'))

// An answer to the selected words. It goes into the message box, so that one message can answer many places.
/** {text, range, target, room} */
const answering = shallowRef(null)
/** What was written about these words before stays until it is in a message, as in every box for comments. */
const notes = reactive({})
const words = computed({ get: () => notes[answering.value?.text] ?? '', set: (value) => (notes[answering.value.text] = value) })
const field = useTemplateRef('field')
function placesOf({ range, target }) {
  const frame = outer.value.getBoundingClientRect()
  const { x, y, width, height } = range.getBoundingClientRect()
  // While the model writes, the words may be drawn anew, and the old ones are nowhere.
  return { target: width ? { x: x - frame.x, y: y - frame.y, width, height } : target, room: { width: frame.width, height: frame.height } }
}
async function answer() {
  const range = document.getSelection().getRangeAt(0).cloneRange()
  answering.value = { text: marked.value.text, range, ...placesOf({ range }) }
  // The field takes the selection away, so this shows what the answer is about.
  CSS.highlights?.set('answered', new Highlight(range))
  marked.value = null
  await nextTick()
  field.value?.focus()
}
function endAnswer() {
  answering.value = null
  CSS.highlights?.delete('answered')
}
onBeforeUnmount(() => answering.value && endAnswer())
function put(note, now) {
  const { text } = answering.value
  delete notes[text]
  endAnswer()
  chat.quote({ ...quoted(text), note }, now)
}
function ask() {
  chat.aside(quoted(marked.value.text))
  document.getSelection().removeAllRanges()
}
function dragText(event) {
  const text = document.getSelection()?.toString().trim()
  if (text && !event.target.draggable) startDrag(event, quoted(text))
}

// What can be done after the work ended early
const last = computed(() => rows.value.at(-1))
const now = useStatus(() => props.view)
provide('now', now)
const { trouble } = now
const place = computed(() => workPlace(props.view.card.state, last.value))
const rests = computed(() => !props.working && ['failed', 'stopped'].includes(props.view.card.state))
/** The server refuses every request as long as there is a picture in it. */
const offersWithout = computed(() => last.value?.kind === 'failed' && last.value.pictures && hasPictures(toRaw(props.view.items)))
// A reply that breaks off with no reason below it: the app was closed in the middle.
const isTold = computed(() => last.value?.kind === 'failed' || (last.value?.kind === 'reply' && last.value.cut && last.value.cut !== 'server'))

/** Shows the row that a line of the record is in, and says whether there is one. */
const found = ref('')
function goTo(line) {
  const n = all.value.findIndex((row) => row.from?.some((item) => item.line === line))
  if (n < 0) return false
  const { kind, key } = all.value[n]
  if (kind === 'work') chat.opened.add(key)
  atEnd.value = false
  start.value = Math.min(start.value, Math.max(0, n - 2))
  found.value = key
  const show = () => inner.value?.querySelector('.found')?.scrollIntoView({ block: 'start' })
  // Rows far away get their real height only when they come near.
  nextTick(() => (show(), requestAnimationFrame(show)))
  setTimeout(() => found.value === key && (found.value = ''), 2000)
  return true
}

defineExpose({ toEnd, goTo })
</script>

<template>
  <div class="thread">
    <!-- It can be focused so that the arrow keys scroll it. -->
    <div ref="outer" :class="['outer', { follows: atEnd }]" tabindex="0" role="log" :aria-label="t('message')" @scroll.passive="scrolled" @wheel.passive="$event.deltaY < 0 && hand($event)" @keydown="hand" @focusin="entered" @pointerdown="hand" @touchmove.passive="hand" @dragstart="dragText">
      <div ref="inner" class="inner">
        <slot name="start" />
        <div v-for="(row, n) in shown" :key="row.key" class="item" :class="{ found: row.key === found }">
          <Said v-if="row.kind === 'said'" :row="row" />
          <Reply v-else-if="row.kind === 'reply'" :row="row" :between="shown[n + 1]?.kind === 'work'" :resumable="rests && row === last"><AtWork v-if="place === 'reply' && row === last" :view="view" below /></Reply>
          <Report v-else-if="row.kind === 'helper'" :row="row" />
          <Work v-else-if="row.kind === 'work'" :row="row" :live="working && row === last" :busy="place === 'step' && row === last ? busyIn(row.parts, view.card.state) : null" />
          <Banner v-else-if="row.kind === 'failed' && row === last" class="failed" tone="danger" :text="fromEngine(row.text)">
            <div v-if="rests" class="ways">
              <Button v-if="offersWithout" @click="emit('continue', true)">{{ tp('without') }}</Button>
              <Button @click="emit('continue', false)">{{ t('again') }}</Button>
            </div>
            <p v-if="rests && offersWithout" class="caption about">{{ tp('withoutAbout') }}</p>
          </Banner>
          <Made v-else-if="row.kind === 'made'" :row="row" />
          <Note v-else :row="row" />
        </div>
        <AtWork v-if="place === 'end' || (trouble && place !== 'reply')" class="next" :view="view" :bare="place !== 'end'" />
        <div v-if="rests && last?.kind !== 'failed'" class="rest">
          <span v-if="!isTold" class="muted">{{ t('interrupted') }}</span>
          <Button @click="emit('continue', false)">{{ t('goOn') }}</Button>
        </div>
        <slot name="end" />
      </div>
    </div>
    <div v-if="marked" class="bar" :style="{ left: `${marked.left}px`, top: `${marked.top}px` }" @pointerdown.prevent>
      <Button kind="quiet" size="small" :icon="ReplyIcon" @click="answer">{{ t('answer') }}</Button>
      <Button v-if="chat.aside" kind="quiet" size="small" :icon="MessageCircleQuestionMark" @click="ask">{{ t('aside') }}</Button>
    </div>
    <Box
      v-if="answering" ref="field" v-model:text="words" :name="`“${quoted(answering.text).title}”`" :question="t('answerPlace')" :spot="{ x: answering.target.x + answering.target.width / 2, y: answering.target.y + answering.target.height }" :target="answering.target" :room="answering.room"
      :chat="chat.quotesTo" :others="waitingIn(chat.quotesTo)" :along="() => answering.text" @close="endAnswer" @post="put"
    />
    <Button v-if="!atEnd" class="newest" size="small" :icon="ArrowDown" @click="toEnd">{{ t('newest') }}</Button>
  </div>
</template>

<style scoped>
/* In a narrow pane the buttons go below the reason. */
.failed {
  flex-wrap: wrap;
}

.failed > :deep(p) {
  flex-basis: 200px;
}

.failed > .about {
  flex-basis: 100%;
}

.ways {
  display: flex;
  gap: var(--space-8);
  margin-inline-start: auto;
}

.thread {
  position: relative;
  min-height: 0;
}

.outer {
  height: 100%;
  /*
   * The scrollbar must not push the text aside when it appears, and the box below stays in line with it. So it always
   * has its room, and as much is left on the other side. WebKit does not keep a `scrollbar-gutter` for our own ones.
   */
  overflow-y: scroll;
  padding-left: var(--space-12);
}

/* Otherwise the browser scrolls up by itself when something above gets shorter. */
.follows {
  overflow-anchor: none;
}

.outer:focus-visible {
  outline-offset: -2px;
}

.inner {
  max-width: 720px;
  margin: 0 auto;
  padding: var(--space-12) var(--space-24) var(--space-16);
}

.item {
  /* Rows far away cost nothing until they come near. */
  content-visibility: auto;
  contain-intrinsic-size: auto 96px;
  padding: var(--space-4) 0;
}

/* A turn that made nothing has nothing to show. */
.item:empty {
  display: none;
}

.found {
  border-radius: var(--radius-8);
  background: var(--color-selected);
}

.item :deep(.actions) {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-small);
}

/* Shown when they are needed, but always there for the keyboard and for screen readers. */
.item:not(:hover, :focus-within) :deep(.actions > :not(.at-work)) {
  opacity: 0;
}

/* In line with the icons of the steps. */
.next {
  padding: var(--space-4) var(--space-8);
}

.rest {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  padding: var(--space-4) 0;
}

.bar {
  position: absolute;
  z-index: 1;
  display: flex;
  padding: var(--space-4);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  background: var(--color-raised);
  box-shadow: var(--shadow-overlay);
  translate: -50% 0;
}

.newest {
  position: absolute;
  bottom: var(--space-8);
  left: 50%;
  border-radius: var(--radius-full);
  box-shadow: var(--shadow-overlay);
  translate: -50% 0;
}
</style>

<style>
::highlight(answered) {
  background: var(--color-text-selection);
}
</style>
