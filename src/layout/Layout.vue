<script setup>
// The frame of a window: the list on the left and up to four panes with tabs.
// Every page of a tab is a child of one box and only gets a place in it. A page that moved to another part of the
// document would load again, so splitting, joining and moving tabs only changes places.
import { computed, onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import { state } from '../store.js'
import { words } from '../words.js'
import ContextMenu from './ContextMenu.vue'
import Dialogs from './Dialogs.vue'
import { aim, drag } from './drag.js'
import { faceOf } from './face.js'
import { hasFrame } from './frame.js'
import { HOLDER } from './keyboard.js'
import Keys from './Keys.vue'
import { picture } from './leaving.js'
import './keys.js'
import { BAR, layout, listOpen, seen, shown, side, used } from './layout.js'
import Side from './Side.vue'
import Start from './Start.vue'
import Switcher from './Switcher.vue'
import TabBar from './TabBar.vue'
import TabCard from './TabCard.vue'
import TabView from './TabView.vue'

const t = words({
  en: { starting: 'Starting…', opening: 'Opening…', width: 'Width of the list', size: 'Size of the panes', left: 'Split to the left', right: 'Split to the right', top: 'Split upwards', bottom: 'Split downwards', window: 'Let go to open it in a window of its own', windows: 'Let go to open them in a window of their own', there: 'Let go to open it in the window there, or in a new one', more: 'and {n} more', back: 'Close the list' },
  ko: { starting: '시작하는 중…', opening: '여는 중…', width: '목록의 너비', size: '칸의 크기', left: '왼쪽으로 나누기', right: '오른쪽으로 나누기', top: '위로 나누기', bottom: '아래로 나누기', window: '놓으면 새 창에서 열립니다', windows: '놓으면 모두 새 창에서 열립니다', there: '놓으면 그 자리의 창이나 새 창에서 열립니다', more: '외 {n}개', back: '목록 닫기' },
})

const area = useTemplateRef('area')
const width = ref(innerWidth)
const measure = () => {
  layout.size = { w: area.value.clientWidth, h: area.value.clientHeight }
  width.value = innerWidth
  if (layout.narrow !== innerWidth < 640) Object.assign(layout, { narrow: !layout.narrow, over: false })
}
const watcher = new ResizeObserver(measure)
onMounted(() => {
  measure()
  watcher.observe(area.value)
})
onUnmounted(() => watcher.disconnect())

const [NARROWEST, WIDEST] = [200, 480]
const inside = (value, from, to) => Math.min(Math.max(value, from), to)
const sideWidth = computed(() => inside(side.width, NARROWEST, Math.min(WIDEST, width.value / 2)))

const pixels = ({ x, y, w, h }) => ({ left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` })

/** 1 where a pane has a neighbour on its right or below, and 0 at the edge of the window. */
const [toRight, toBottom] = [({ x, w }) => Number(x + w < layout.size.w), ({ y, h }) => Number(y + h < layout.size.h)]
/**
 * The page of a pane with its edge. On the left, the edge lies around the page. Above, it lies just below the row of tabs, as far
 * below a tab as the button for the list stands beside it. The last line of pixels on the right and
 * below is the edge to the neighbour, so two pages share one. What lies outside of the window is not seen.
 */
const pageOf = ({ x, y, w, h }) => pixels({ x: x - 1, y: y + BAR, w: w + 2 - toRight({ x, w }), h: h - BAR + 1 - toBottom({ y, h }) })
/** What a tab gets of it: all but that line. The page of a browser pane would cover it. */
const boxes = computed(() => new Map([...seen.value].map(([id, box]) => [id, { ...box, w: box.w - toRight(box), h: box.h - toBottom(box) }])))

/**
 * The bar in the row of tabs where the dragged ones will go, on the screen: in the middle of the room that TabBar.vue opens there.
 * It is drawn here, because the row fades at its ends and would cut off the number below the bar.
 */
const drop = ref(null)
watch(aim, (target) => {
  const row = target?.row && document.getElementById(`row-${target.row}`)
  if (!row) return (drop.value = null)
  const tab = target.before ? document.getElementById(`tab-${target.before}`) : row.lastElementChild
  const [all, one] = [row, tab ?? row].map((element) => element.getBoundingClientRect())
  const x = !tab ? all.left + 12 : target.before ? one.left - 8 : one.right + 6
  drop.value = { x: inside(x, all.left, all.right - 2), y: all.top + 8 }
}, { flush: 'post' })
/** Below the bar and the number under it, so that the label at the mouse does not hide them. */
const labelTop = computed(() => (drop.value && drag.count > 1 ? Math.max(drag.y + 12, drop.value.y + 50) : drag.y + 12))

/** What hangs at the mouse. Outside of the window it is something else, see leaving.js. */
const left = computed(() => drag.out && picture.works)
const held = computed(() => drag.at && drag.taken && !left.value && faceOf({ at: drag.at }))

/** Follows the mouse until it is let go. */
function follow(event, move) {
  if (event.button !== 0) return
  event.currentTarget.setPointerCapture(event.pointerId)
  const ends = ['pointerup', 'pointercancel']
  const end = () => {
    removeEventListener('pointermove', move)
    ends.forEach((name) => removeEventListener(name, end))
  }
  addEventListener('pointermove', move)
  ends.forEach((name) => addEventListener(name, end))
}
const STEP = 24
const stepOf = ({ key }) => ({ ArrowLeft: -STEP, ArrowUp: -STEP, ArrowRight: STEP, ArrowDown: STEP })[key]

function sizeSide(event) {
  const step = stepOf(event)
  if (step) side.width = inside(sideWidth.value + step, NARROWEST, WIDEST)
}

/** Puts the line of a fork at this many pixels from its start. */
function cut({ fork, box, from, to }, at) {
  fork.at = inside(at, from, to) / (fork.dir === 'row' ? box.w : box.h)
}
const moveLine = (event, line) => follow(event, ({ clientX, clientY }) => {
  const { x, y } = area.value.getBoundingClientRect()
  cut(line, line.fork.dir === 'row' ? clientX - x - line.box.x : clientY - y - line.box.y)
})
function sizePanes(event, line) {
  const step = stepOf(event)
  if (!step) return
  event.preventDefault()
  cut(line, line.first + step)
}
const lineBox = ({ fork: { dir }, box: { x, y, w, h }, first }) => (dir === 'row' ? { x: x + first - 4, y, w: 8, h } : { x, y: y + first - 4, w, h: 8 })

/** A click or the keyboard in a pane makes it the one in use. A frame inside a page takes the focus without an event. */
const useTab = (id) => {
  const pane = shown.value.leaves.find(({ leaf }) => leaf.active === id)
  if (pane) layout.focus = shown.value.small ? layout.focus : pane.leaf.id
}
const useFrame = () => setTimeout(() => {
  const view = document.activeElement?.tagName === 'IFRAME' && document.activeElement.closest('[role=tabpanel]')
  if (view) useTab(view.id.slice('view-'.length))
})
addEventListener('blur', useFrame)
onUnmounted(() => removeEventListener('blur', useFrame))
</script>

<template>
  <div class="layout" :class="{ dragging: drag.at }" :inert="!state.ready">
    <template v-if="listOpen">
      <button v-if="layout.narrow" type="button" class="shade" :aria-label="t('back')" @click="listOpen = false" />
      <div class="side" :class="{ over: layout.narrow }" :style="{ width: `${sideWidth}px` }" @keydown.esc="layout.over && (listOpen = false)">
        <Side />
        <div
          class="line upright"
          role="separator"
          tabindex="0"
          aria-orientation="vertical"
          :aria-label="t('width')"
          :aria-valuenow="sideWidth"
          :aria-valuemin="NARROWEST"
          :aria-valuemax="WIDEST"
          @pointerdown="follow($event, ({ clientX }) => (side.width = inside(clientX, NARROWEST, WIDEST)))"
          @keydown="sizeSide"
          @dblclick="side.width = 240"
        />
      </div>
    </template>
    <main id="panes" ref="area">
      <div v-for="{ leaf, box } in shown.leaves" :key="leaf.id" class="place page" :style="pageOf(box)" />
      <p v-if="!state.ready && !state.broken" class="starting muted" role="status">{{ t('starting') }}</p>
      <template v-if="state.ready">
        <TabBar v-for="({ leaf, box }, n) in shown.leaves" :key="leaf.id" class="place" :style="{ ...pixels({ ...box, h: BAR }), 'reading-order': 2 * n }" :pane="leaf" :corner="n === 0" :top="hasFrame && box.y === 0" :end="hasFrame && box.y === 0 && box.x + box.w > layout.size.w - 1" :main="shown.leaves.length > 1 ? leaf.id === used().id : null" @focusin="layout.focus = leaf.id" />
        <Start v-if="!layout.tabs.length" class="first" />
        <TabView
          v-for="tab in layout.tabs"
          :key="tab.id"
          class="view"
          :tab="tab"
          :box="boxes.get(tab.id)"
          :style="{ 'reading-order': 2 * [...seen.keys()].indexOf(tab.id) + 1 }"
          @focusin="useTab(tab.id)"
          @pointerdown.capture="useTab(tab.id)"
        />
      </template>
      <div
        v-for="line in shown.forks"
        :key="line.fork.id"
        class="place line"
        :class="{ upright: line.fork.dir === 'row' }"
        :style="{ ...pixels(lineBox(line)), 'reading-order': 9 }"
        role="separator"
        tabindex="0"
        :aria-orientation="line.fork.dir === 'row' ? 'vertical' : 'horizontal'"
        :aria-label="t('size')"
        :aria-valuenow="Math.round(line.fork.at * 100)"
        @pointerdown="moveLine($event, line)"
        @keydown="sizePanes($event, line)"
        @dblclick="line.fork.at = 0.5"
      />
      <div v-if="aim && !aim.row" class="place target" :style="pixels(aim.box)" />
    </main>
    <div v-if="held" class="dragged" :class="{ several: drag.count > 1 }" :style="{ ...held.tint, left: `${drag.x + 12}px`, top: `${labelTop}px`, transform: `translate(min(0px, 100vw - ${drag.x + 24}px - 100%), min(0px, 100vh - ${drag.y + 24}px - 100%))` }">
      <component :is="held.icon" class="of" :size="16" aria-hidden="true" />
      <span class="name"><span v-if="held.project" class="of"><span class="clip">{{ held.project }}</span>{{ ' / ' }}</span><span class="clip">{{ held.title }}</span></span>
      <b v-if="drag.count > 1">{{ t('more', { n: drag.count - 1 }) }}</b>
      <!-- Here and not in the coloured part, where this label would lie over it. -->
      <b v-if="aim?.side">{{ t(aim.side) }}</b>
    </div>
    <div v-if="drop" class="drop" :style="{ left: `${drop.x}px`, top: `${drop.y}px` }" aria-hidden="true"><b v-if="drag.count > 1" class="numbers">{{ drag.count }}</b></div>
    <p v-if="drag.out && !drag.over" :class="left ? 'unseen' : 'outside'" role="status">{{ t(drag.late ? 'there' : drag.count > 1 ? 'windows' : 'window') }}</p>
  </div>
  <TabCard />
  <textarea :id="HOLDER" class="unseen" tabindex="-1" :aria-label="t('opening')" />
  <ContextMenu />
  <Switcher v-if="layout.dialog?.name === 'switch'" />
  <Keys v-else-if="layout.dialog?.name === 'keys'" />
  <Dialogs v-else-if="layout.dialog" />
</template>

<style scoped>
.layout {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
}

.dragging,
.dragging :deep(*) {
  cursor: grabbing !important;
}

.side {
  position: relative;
  flex: none;
}

.over {
  position: absolute;
  inset: 0 auto 0 0;
  z-index: 2;
  border-inline-end: var(--border-thin) solid var(--color-border);
  box-shadow: var(--shadow-overlay);
}

.shade {
  position: absolute;
  inset: 0;
  z-index: 1;
  border: 0;
  background: var(--color-scrim);
}

main {
  position: relative;
  flex: 1;
  min-width: 0;
  /* Not `hidden`: then the browser could still scroll it, to show a line of a pane for example. */
  overflow: clip;
  /* The edge of a page beside the list lies on the last line of the list. */
  overflow-clip-margin: 1px;
  /* One ground for the list and the tabs. */
  background: var(--color-surface);
  /* The keyboard goes through the panes in the order of the screen: tabs, page, tabs, page. */
  reading-flow: source-order;
}

.place {
  position: absolute;
}

.first {
  position: absolute;
  inset: 41px 0 0;
}

/* It is there before anything else, so that nothing flashes while the window starts. */
.page {
  border: var(--border-thin) solid var(--color-border);
  border-start-start-radius: 13px;
  border-start-end-radius: 13px;
  background: var(--color-canvas);
}

/* Both cut off what lies outside of it. */
.first,
.view {
  border-start-start-radius: var(--radius-12);
  border-start-end-radius: var(--radius-12);
}

/* What can be grabbed is wider than the edge of the page, which the line lies on. It is over the rows of tabs. */
.line {
  z-index: 1;
  touch-action: none;
  user-select: none;
}

.line::after {
  content: '';
  position: absolute;
  inset: 50% 0 auto;
  height: 1px;
}

.upright::after {
  inset: 0 auto 0 50%;
  width: 1px;
  height: auto;
}

.line:not(.upright) {
  cursor: row-resize;
}

.upright {
  cursor: col-resize;
}

.line:hover::after,
.line:active::after,
.line:focus-visible::after {
  background: var(--color-accent);
  outline: 1px solid var(--color-accent);
}

.line:focus-visible {
  outline: none;
}

.side > .line {
  position: absolute;
  inset: 0 -4px 0 auto;
  z-index: 1;
  width: 8px;
}

.target {
  z-index: 1;
  border: var(--border-thick) solid var(--color-accent);
  background: color-mix(in srgb, var(--color-accent) 16%, transparent);
  pointer-events: none;
}

.drop {
  position: fixed;
  z-index: 3;
  width: 2px;
  height: 24px;
  border-radius: 1px;
  background: var(--color-accent);
  pointer-events: none;
}

.drop > b {
  position: absolute;
  top: 28px;
  left: -8px;
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: var(--radius-full);
  background: var(--color-accent);
  color: var(--color-on-accent);
  font-size: 11px;
  font-weight: var(--weight-semibold);
}

.dragged,
.outside {
  position: fixed;
  z-index: 3;
  display: flex;
  align-items: center;
  gap: var(--space-8);
  height: var(--control-medium);
  padding: 0 var(--space-12);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  background: var(--color-raised);
  box-shadow: var(--shadow-overlay);
  pointer-events: none;
}

.dragged {
  width: max-content;
  max-width: 320px;
}

/* A second card behind it, with its ground and its edge. */
.several {
  box-shadow: var(--space-4) var(--space-4) 0 -1px var(--color-surface), var(--space-4) var(--space-4) 0 var(--color-border), var(--shadow-overlay);
}

.dragged > svg,
.dragged b {
  flex: none;
}

.dragged b {
  font-weight: var(--weight-medium);
}

.of {
  color: var(--tint-ink);
}

.name {
  display: flex;
  min-width: 0;
  white-space: pre;
}

/* The project. */
.name > .of {
  display: flex;
  min-width: 0;
}

.name > .of > .clip {
  max-width: 96px;
}

/* The title gives way first, but something of it stays. */
.name > .clip {
  flex-shrink: 9999;
  min-width: 40px;
  min-width: calc-size(max-content, min(size, 40px));
}

.outside {
  bottom: var(--space-24);
  left: 50%;
  translate: -50%;
}

/* A start is usually over before anyone can read this, so it waits a little. */
.starting {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  animation: appear var(--duration-normal) 300ms both;
}

@keyframes appear {
  from {
    opacity: 0;
  }
}
</style>
