<script setup>
// The tabs above one pane, and what can be done with the pane. They behave as in Chrome and have the colour of their project.
import { ChevronDown, Plus, X } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, onUpdated, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { inApp } from '../host.js'
import { panes } from '../panes.js'
import { foldersIn, state } from '../store.js'
import Button from '../ui/Button.vue'
import Menu from '../ui/Menu.vue'
import { words } from '../words.js'
import { again as moveCard, away, focused, hush, over } from './card.js'
import { aim, drag, startDrag } from './drag.js'
import { faceOf } from './face.js'
import Fold from './Fold.vue'
import { keysOf } from './keys.js'
import { allWith, canReopen, canSplit, chatNear, chosenIn, close, closeAll, closeOthers, enterTab, first, homeOf, layout, lead, moveTab, open, pick, reopen, show, shown, splitWith, tabOf, used } from './layout.js'
import { openMenu } from './menu.js'
import { GAP, keep, SHOWN, twoOf } from './row.js'
import { stand } from './spread.js'
import { giveBack, tearOff } from './travel.js'
import { newTerminal } from '../terminal/open.js'

const props = defineProps({
  /** A leaf of tree.js. */
  pane: { type: Object, required: true },
  /** How far to the right of the row the page below begins, in pixels. */
  page: { type: Number, default: 0 },
  /** The one in the corner has the button for the list. */
  corner: Boolean,
  /** In the first row, which moves the window. The last one there leaves room for the buttons of the window. */
  top: Boolean,
  end: Boolean,
  /** Whether the keys and the list work on this pane, or null if it is the only one. */
  main: { type: Boolean, default: null },
})

const t = words({
  en: { tabs: 'Tabs', all: 'All tabs of this pane', close: 'Close', several: 'Close {n} tabs', others: 'Close the others', right: 'Split to the right', down: 'Split downwards', left: 'Move left', next: 'Move right', window: 'Move to a new window', back: 'Move back to the first window', reopen: 'Open the last closed tab', chosen: 'one of several', more: 'Open a tab', folder: 'Needs a folder', app: 'Only in the app' },
  ko: { tabs: '탭', all: '이 칸의 모든 탭', close: '닫기', several: '탭 {n}개 닫기', others: '나머지 닫기', right: '오른쪽으로 나누기', down: '아래로 나누기', left: '왼쪽으로 옮기기', next: '오른쪽으로 옮기기', window: '새 창으로 옮기기', back: '원래 창으로 돌려보내기', reopen: '마지막에 닫은 탭 열기', chosen: '함께 선택됨', more: '탭 열기', folder: '폴더가 필요합니다', app: '앱에서만 됩니다' },
})

const chosen = computed(() => chosenIn(props.pane))
const several = computed(() => chosen.value.length > 1)
const tabs = computed(() => props.pane.tabs.map((id) => {
  const tab = tabOf(id)
  const face = faceOf(tab)
  const [on, isChosen] = [id === props.pane.active, chosen.value.includes(id)]
  const many = several.value && isChosen
  // A narrow tab hides most of its name, but not from a screen reader.
  return { ...face, id, at: tab.at, on, many, isChosen, two: twoOf(face.title), label: [face.name, face.whose, face.news, many && t('chosen')].filter(Boolean).join(', ') }
}))

const bar = useTemplateRef('bar')
const element = (id) => document.getElementById(`tab-${id}`)
const crowded = ref(false)
function measure() {
  if (bar.value && !kept.value) crowded.value = bar.value.scrollWidth > bar.value.clientWidth + 1
}
/** Not while somebody closes one tab after the other: the row stays where it is. */
const toShown = () => kept.value || drag.at || element(props.pane.active)?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
/** Tells the page below where the shown tab stands. */
function place() {
  const id = props.pane.active
  const tab = id && element(id)
  if (!tab) return
  const [one, all] = [tab, bar.value.parentElement].map((box) => box.getBoundingClientRect())
  stand(id, Math.round(one.x + one.width / 2 - all.x) - props.page, Math.round(one.width))
}
onUpdated(place)
const watcher = new ResizeObserver(() => (measure(), toShown(), moveCard(), place()))
// With its edges, because the room that closed tabs leave is no other size.
onMounted(() => watcher.observe(bar.value, { box: 'border-box' }))
onUnmounted(() => watcher.disconnect())
watch(() => [props.pane.active, props.pane.tabs.length], ([active, count], [before, old] = []) => nextTick(() => {
  measure()
  if (active !== before) seek = true
  if (active !== before || count > old) toShown()
  place()
}), { immediate: true })
// At its ends, the row moved along with the mouse. What was dropped has its new place before the row moves to it.
watch(() => Boolean(drag.at), (now) => now || props.main === false || toShown(), { flush: 'post' })

const again = () => ({ label: t('reopen'), keys: keysOf('reopen'), disabled: !canReopen.value, run: reopen })
/** For a tab and all that are chosen with it. */
const menuOf = (id) => {
  const ids = allWith(id)
  const all = () => ids.map((one) => tabOf(one).at)
  const { id: pane } = homeOf(id)
  return [
    { label: ids.length > 1 ? t('several', { n: ids.length }) : t('close'), keys: keysOf('close'), run: () => closeAll(id) },
    { label: t('others'), disabled: ids.length === props.pane.tabs.length, run: () => closeOthers(id) },
    again(),
    null,
    { label: t('right'), keys: keysOf('right'), disabled: !canSplit(pane, 'right'), run: () => splitWith(id, 'right') },
    { label: t('down'), keys: keysOf('down'), disabled: !canSplit(pane, 'bottom'), run: () => splitWith(id, 'bottom') },
    { label: t('left'), keys: keysOf('move'), run: () => (lead(id), moveTab(-1)) },
    { label: t('next'), keys: keysOf('moveBack'), run: () => (lead(id), moveTab(1)) },
    { label: t('window'), run: () => tearOff(all(), null, ids.indexOf(id)) },
    ...(first ? [] : [{ label: t('back'), run: () => giveBack(all(), ids.indexOf(id)) }]),
  ]
}
/** Where the dragged tabs will go in this row: the tab they go before, 'end', or ''. Room opens there, see Layout.vue for the bar in it. */
const gap = computed(() => (aim.value?.row === props.pane.id ? aim.value.before || 'end' : ''))
const list = computed(() => tabs.value.map(({ id, full, icon, on }) => ({ label: full, icon, checked: on, run: () => show(id) })))

// Whoever closes several tabs one after the other finds each `×` in the same place, until the mouse leaves the row.
/** The widths that the tabs keep meanwhile, by id, or null, and the room after the last one. */
const kept = shallowRef(null)
const room = ref(0)
/** After that, the shown tab comes into sight: one that is new there, or one that was in sight. */
let seek = false
/** The tab on whose `×` the pointer went down. Under a finger that shows a tab, the button appears only then. */
let pressed = ''
/** What the first press of a double click went down on. */
let began = ''
function shut(event, id) {
  if (event.pointerType && pressed !== id) return show(id)
  // The second one must not hit a `×` that came under the mouse meanwhile.
  if (event.detail > 1 && began === 'tab') return
  goOn(event, id, () => close(id))
}

/** Closes a tab with the mouse, so that the next one comes to lie where this one was. */
function goOn(event, id, act) {
  const ids = props.pane.tabs
  const n = ids.indexOf(id)
  const widths = ids.map((one) => element(one).getBoundingClientRect().width)
  const { scrollLeft, clientWidth } = bar.value
  act()
  const row = shown.value.leaves.find(({ leaf }) => leaf.id === props.pane.id)?.leaf
  if (event.pointerType !== 'mouse' || !row?.tabs.length || row.tabs.length !== widths.length - 1) return
  const next = keep(widths, n, row.tabs.indexOf(row.active))
  const whole = next.widths.reduce((all, width) => all + width + GAP, 24 - GAP)
  if (!kept.value) seek = false
  kept.value = Object.fromEntries(row.tabs.map((one, i) => [one, next.widths[i]]))
  // A row that was moved must not slip back either.
  room.value = Math.max(next.room, scrollLeft && scrollLeft + clientWidth - whole)
}

/** The tabs grow again. A row that the person moved away from the shown tab stays there. */
function letGo() {
  const [tab, row] = [element(props.pane.active), bar.value].map((one) => one?.getBoundingClientRect())
  seek ||= Boolean(tab && row) && tab.left >= row.left && tab.right <= row.right
  kept.value = null
  room.value = 0
  nextTick(() => (measure(), grown()))
}
const grown = () => (seek && toShown(), moveCard())
/** Beside the `+` and below the row there is a margin, because nobody moves the mouse in a straight line. */
function leave({ type, clientX: x, clientY: y }) {
  const { left, right, bottom } = bar.value.getBoundingClientRect()
  if (type === 'pointerleave' || x < left || x > right + 60 || y > bottom + 40) letGo()
}
watch(kept, (now, before) => {
  if (Boolean(now) === Boolean(before)) return
  const change = now ? 'addEventListener' : 'removeEventListener'
  window[change]('pointermove', leave)
  document.documentElement[change]('pointerleave', leave)
}, { flush: 'sync' })
// Before, because afterwards nothing watches it any more, and the window would go on telling a row that is gone.
onBeforeUnmount(() => (kept.value = null))
watch(() => props.pane.tabs, (now) => kept.value && now.some((id) => !(id in kept.value)) && letGo(), { deep: true })

/** Several are only let go when the button comes up, because this may be the start of a drag of all of them. */
const holdsAll = (event, id) => !event.shiftKey && !event.ctrlKey && allWith(id).length > 1

function down(event, { id, at }) {
  pressed = ''
  if (event.button !== 0) return
  // Showing it now, not when the button comes up, feels faster. The keyboard follows with the click.
  const all = holdsAll(event, id)
  if (!all) pick(id, { shift: event.shiftKey, ctrl: event.ctrlKey })
  // A shown tab has a place for its letters, also in a row that keeps its widths.
  if (kept.value?.[id] < SHOWN) kept.value = { ...kept.value, [id]: SHOWN }
  // One that was just taken out does not come along.
  if (all || layout.active === id) startDrag(event, at, id)
}

function sink(event) {
  const onShut = event.target.closest('.shut')
  if (event.detail < 2) began = onShut ? 'shut' : 'tab'
  // With these keys, the tab itself gets the keyboard, because the next key is for all that are chosen.
  if (event.button !== 0 || onShut || !(event.shiftKey || event.ctrlKey)) event.preventDefault()
}

function press(event, { id }) {
  if (event.target !== event.currentTarget) return
  const all = [...bar.value.children]
  const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key]
  const how = { shift: event.shiftKey, ctrl: event.ctrlKey }
  if (step) all.at((all.indexOf(event.currentTarget) + step) % all.length).focus()
  else if (event.key === 'Home') all[0].focus()
  else if (event.key === 'End') all.at(-1).focus()
  else if (event.key === 'Enter' || event.key === ' ') how.shift || how.ctrl ? pick(id, how) : show(id)
  else if (event.key === 'Escape' && several.value) pick(props.pane.active, {})
  else if (event.key === 'Delete') closeAll(id)
  else return
  event.preventDefault()
}

const starts = computed(() => {
  const chat = chatNear(props.pane)
  // The folder that the person works in: of that chat, of this pane, or of the newest chat.
  const folder = state.cards[chat]?.folder ?? tabOf(props.pane.active)?.at.folder ?? foldersIn(state.cards)[0]
  // The page of copies belongs to the original folder. That one stays when a copy is removed.
  const origin = Object.values(state.cards).find((card) => card.copy_of && card.folder === folder)?.copy_of ?? folder
  const item = (at, { app, key, run = () => open(at) } = {}) => {
    const missing = app && !inApp ? 'app' : 'folder' in at && !at.folder ? 'folder' : ''
    return { icon: panes[at.pane].icon, label: panes[at.pane].title({}), disabled: Boolean(missing), keys: missing ? t(missing) : key && keysOf(key), run: () => (focusHere(), run()) }
  }
  return [
    item({ pane: 'new' }, { key: 'new' }),
    null,
    item({ pane: 'files', folder, path: '', chat }),
    item({ pane: 'terminal', folder }, { app: true, key: 'terminal', run: () => newTerminal({ folder, chat }) }),
    item({ pane: 'browser', chat }, { app: true }),
    item({ pane: 'canvas', folder, path: '', chat }),
    item({ pane: 'preview', folder, path: '', chat }),
    item({ pane: 'worktrees', folder: origin }),
  ]
})
const focusHere = () => (layout.focus = homeOf(props.pane.active)?.id ?? used().id)
</script>

<template>
  <!-- While tabs close one after the other, a press that comes too late must not move the window. -->
  <div class="bar" :class="{ aside: main === false, last: end, top }" :data-bar="(top && !kept) || null">
    <Fold v-if="corner" class="corner" />
    <div
      :id="`row-${pane.id}`"
      ref="bar"
      class="tabs"
      :class="{ kept, several }"
      :style="{ paddingInlineEnd: `${12 + room}px` }"
      role="tablist"
      aria-multiselectable="true"
      :aria-label="t('tabs')"
      :aria-current="main || null"
      @wheel.passive="hush(), (bar.scrollLeft += $event.deltaY)"
      @scroll.passive="moveCard(), place()"
      @transitionend="$event.propertyName === 'width' && (grown(), place())"
    >
      <div
        v-for="(tab, n) in tabs"
        :id="`tab-${tab.id}`"
        :key="tab.id"
        class="tab"
        :class="{ on: tab.on, many: tab.many, marked: tab.mark, tinted: tab.colour, 'gap-before': gap === tab.id, 'gap-after': gap === 'end' && n === tabs.length - 1 }"
        :style="{ ...tab.tint, width: kept && `${kept[tab.id]}px` }"
        role="tab"
        :tabindex="tab.on ? 0 : -1"
        :aria-label="tab.label"
        :aria-selected="tab.isChosen"
        :aria-current="(tab.on && tab.many) || null"
        :aria-controls="`view-${tab.id}`"
        aria-keyshortcuts="Delete"
        @mousedown="sink"
        @pointerdown="down($event, tab)"
        @pointerenter="over($event, tab.id)"
        @pointerleave="away"
        @focus="focused(tab.id)"
        @blur="hush"
        @click="$event.shiftKey || $event.ctrlKey ? enterTab() : show(tab.id)"
        @auxclick="$event.button === 1 && goOn($event, tab.id, () => close(tab.id))"
        @contextmenu="openMenu($event, tab.name, menuOf(tab.id))"
        @keydown="press($event, tab)"
      >
        <component :is="tab.icon" class="icon" :class="[tab.tone, { turns: tab.turns }]" :size="16" aria-hidden="true" />
        <span class="title"><template v-if="tab.project"><span class="of">{{ tab.project }}</span><span class="of">{{ ' / ' }}</span></template><span>{{ tab.title }}</span></span>
        <span class="two">{{ tab.two }}</span>
        <span v-if="tab.mark" class="dot" />
        <!-- The card stands where a tooltip would. -->
        <Button class="shut" kind="quiet" size="small" tabindex="-1" :icon="X" :label="t('close')" :title="null" @pointerdown.stop="pressed = tab.id" @click.stop="shut($event, tab.id)" />
      </div>
    </div>
    <div class="end more"><Menu size="small" :label="t('more')" :icon="Plus" :items="starts" /></div>
    <div v-if="crowded" class="end">
      <Menu size="small" :label="t('all')" :icon="ChevronDown" :items="list" />
    </div>
  </div>
</template>

<style scoped>
/* What lies behind it is in Layout.vue: the ground, and the upper edge of the page, which the shown tab covers. */
.bar {
  display: flex;
  height: 40px;
  /* Over the page below, which begins where the curve of the shown tab ends. */
  z-index: 1;
}

/* The sizes are those of Chrome 161: 6px above a tab, below its ground and between two tabs. */
.tabs {
  display: flex;
  flex: 0 1 auto;
  gap: var(--space-6);
  min-width: 0;
  height: 42px;
  margin-block-end: calc(-1 * var(--space-2));
  margin-inline-start: var(--space-12);
  padding: var(--space-6) var(--space-12) 0;
  overflow: auto hidden;
  scroll-padding-inline: var(--space-24);
  scrollbar-width: none;
  /* An end with more behind it fades out. A row without more has no scroll timeline, so it stays as it is. */
  mask-image: linear-gradient(to right, transparent min(6px, var(--before, 0px)), black var(--before, 0px) calc(100% - var(--after, 0px)), transparent);
  animation: ends linear both;
}

/* In a rule of its own. The build would put the two together, and a browser that does not know that short form drops both. */
.bar > .tabs {
  animation-timeline: scroll(self inline);
}

/* Only a colour with a name can change slowly inside a gradient. */
@property --foot {
  syntax: '<color>';
  inherits: true;
  initial-value: transparent;
}

@keyframes ends {
  0% {
    --before: 0px;
    --after: 20px;
  }

  1%,
  99% {
    --before: 20px;
    --after: 20px;
  }

  100% {
    --before: 20px;
    --after: 0px;
  }
}

/* It has no padding, so that the sizes further down are those of the whole tab. */
.tab {
  position: relative;
  isolation: isolate;
  display: flex;
  flex: 0 1 auto;
  align-items: center;
  gap: var(--space-8);
  width: 232px;
  min-width: 64px;
  height: 28px;
  border-radius: var(--radius-8);
  color: var(--color-text-muted);
  container-type: inline-size;
  white-space: pre;
  user-select: none;
  touch-action: none;
}

/* The shown one always has a place for its `×`. */
.on {
  min-width: 88px;
}

.tabs:not(.kept) > .tab {
  transition: width var(--duration-normal) var(--ease-out);
}

.kept > .tab {
  flex-shrink: 0;
  min-width: 0;
}

.icon {
  flex: none;
  margin-inline-start: var(--space-8);
  color: var(--tint-ink);
}

/* The ground. */
.tab::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  border: var(--border-thin) solid transparent;
  border-radius: var(--radius-8);
  background: var(--tint);
  transition: background-color var(--duration-fast) var(--ease-out);
}

.tab:hover::before {
  background-color: var(--tint-hover);
}

.many {
  color: var(--color-text);
  font-weight: var(--weight-semibold);
}

.many::before {
  background-color: var(--tint-chosen);
}

.many:hover::before {
  background-color: var(--tint-both);
}

/* Beside chosen ones, one that is not chosen is paler under the mouse than they are, and one without a colour has no ground. */
.several > .tab:not(.many, .on):hover::before {
  background-color: color-mix(in srgb, var(--tint), var(--tint-hover));
}

.several > .tab:not(.tinted, .many, .on, :hover)::before {
  background-color: transparent;
}

.on,
.tinted:hover {
  color: var(--color-text);
}

/* It is one with the page below. Where the two meet, it widens. */
.tab.on::before {
  inset-block-end: 7px;
  border-color: var(--color-border);
  border-bottom: 0;
  border-end-start-radius: 0;
  border-end-end-radius: 0;
}

/*
 * It keeps its colour in every pane. In the pane in use, the colour goes on into the bar below. In the others it melts into the page: from
 * 12px below the top of the tab down to the page, 35px. The tab and the curve at its foot are two boxes with one and the same fade.
 */
.tab::before,
.on::after {
  --foot: var(--tint);
}

.tab.on::before,
.on::after {
  --melt: linear-gradient(var(--tint) 12px, var(--foot) 35px);
  transition: --foot calc(0.4 * var(--duration-normal)) var(--ease-out);
}

.tab.on::before {
  background: var(--melt) 0 0 / 100% 35px no-repeat border-box;
}

.aside .tab.on::before,
.aside .on::after {
  --foot: var(--color-canvas);
  /* The colour in the bar goes first, see spread.js. */
  transition-delay: calc(0.6 * var(--duration-normal));
}

/*
 * The curve at its foot. The radius, 14px, is that of the button for the list and the 6px between the two, beside it and below it,
 * so both turn about one point. The box reaches 12px past the tab, the room of the row: the 2px left out lie on the line below.
 */
.on::after {
  --curve: transparent 13.75px, var(--color-border) 14.25px 14.75px, transparent 15.25px;
  --hole: transparent 13.75px, black 14.25px;
  content: '';
  position: absolute;
  inset: auto -12px -7px;
  z-index: -1;
  height: 15px;
  /* It lies over the corner of the tab beside it, which stays that tab's to press. */
  pointer-events: none;
  background:
    radial-gradient(circle at -2px 0, var(--curve)) left / 13px 100% no-repeat,
    radial-gradient(circle at calc(100% + 2px) 0, var(--curve)) right / 13px 100% no-repeat,
    var(--melt) 0 -20px / 100% 35px no-repeat;
  mask:
    radial-gradient(circle at -2px 0, var(--hole)) left / 13px 100% no-repeat,
    radial-gradient(circle at calc(100% + 2px) 0, var(--hole)) right / 13px 100% no-repeat,
    linear-gradient(black 0 0) center / calc(100% - 24px) 100% no-repeat;
}

/* Room for the bar that shows where dragged tabs will go: 6px on each side of its 2px. */
.gap-before {
  margin-inline-start: var(--space-8);
}

.gap-after {
  margin-inline-end: var(--space-8);
}

/* With several panes, the title in the pane in use stands out from those of the others. */
.aside .on:not(.many) {
  color: var(--color-text-muted);
}

.tab:focus-visible {
  outline-offset: -2px;
}

.title {
  display: flex;
  flex: 1;
  min-width: 0;
  margin-inline-end: var(--space-32);
}

.title > span {
  flex: none;
  overflow: hidden;
  text-overflow: ellipsis;
}

.title > :last-child {
  flex: 0 1 auto;
  min-width: 0;
}

.of {
  color: var(--tint-ink);
}

/* The name of the project. */
.title > :first-child:not(:last-child) {
  max-width: max(40%, 40px);
}

/* The first letters, for a tab without room for a title. */
.two {
  display: none;
  flex: 1;
  min-width: 0;
  overflow: hidden;
}

/*
 * Pressed on 24px, seen on 20px: 4px from the top, the bottom and the side of its tab, with the corner of the tab less those 4px.
 * The ground is drawn inside the edge and the padding, where its corner is 2px less than that of the button.
 */
.tab .shut {
  position: absolute;
  right: 2px;
  padding: var(--space-2);
  border-radius: 6px;
  background-clip: content-box;
  transition: none;
}

.tab .shut:hover {
  background-color: color-mix(in srgb, currentColor 16%, transparent);
  background-clip: content-box;
}

/* Something that is not sent or not saved has its sign where the `×` is. */
.dot {
  position: absolute;
  right: var(--space-4);
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
}

.dot::after {
  content: '';
  width: 8px;
  height: 8px;
  border-radius: var(--radius-full);
  background: var(--color-text-muted);
}

.marked:not(:hover, :focus-visible) .shut,
.tab:is(:hover, :focus-visible) .dot {
  visibility: hidden;
}

/* From here on, a title next to the project would be down to one letter. */
@container (width <= 168px) {
  .title > :not(:last-child) {
    display: none;
  }
}

/* The title needs the place of the `×`, which comes with the mouse or the keyboard. */
@container (width <= 132px) {
  .title {
    margin-inline-end: var(--space-8);
  }

  .tab:not(.on, :hover, :focus-visible) .shut {
    visibility: hidden;
  }

  .tab:is(.on, .marked, :hover, :focus-visible) .title {
    margin-inline-end: 28px;
  }
}

/* Beside the `×` there is no place for three letters. */
@container (width < 100px) {
  .tab:is(.on, .marked, :hover, :focus-visible) .title {
    display: none;
  }

  .tab:is(.on, .marked, :hover, :focus-visible) .two {
    display: block;
  }
}

/* Only two letters, and the `×` takes their place. The sign for something not sent goes to the corner. */
@container (width < 88px) {
  .title {
    display: none;
  }

  .two {
    display: block;
    margin-inline-start: calc(-1 * var(--space-2));
  }

  .tab:is(.on, :hover, :focus-visible) .two {
    visibility: hidden;
  }

  .dot {
    top: var(--space-4);
    right: var(--space-4);
    width: 6px;
    height: 6px;
  }

  .dot::after {
    width: 6px;
    height: 6px;
  }
}

.end {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  padding: 0 var(--space-8);
}

.more {
  padding: 0;
  margin-inline-end: auto;
}

/* However many tabs there are, a hand finds a place to move the window. */
.top .more {
  padding-inline-end: var(--space-24);
}

.last {
  padding-inline-end: 144px;
}

/* What is missing for an entry of the menu is there to be read. */
.more :deep(.row:disabled > .keys) {
  color: var(--color-text-muted);
}

/* The row begins under the button for the list, so that there is room for the curve of the first tab. */
.corner + .tabs {
  margin-inline-start: calc(-1 * var(--space-12));
}

.info {
  color: var(--color-info);
}

.success {
  color: var(--color-success);
}

.warning {
  color: var(--color-warning-mark);
}

.danger {
  color: var(--color-danger-mark);
}

.turns {
  animation: turn 1.2s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}
</style>
