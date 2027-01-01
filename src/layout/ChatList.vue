<script setup>
// A tree of projects and chats. Only the rows that can be seen are drawn, so a thousand chats cost as little as ten.
// The keyboard stays on the list itself and `current` moves, because rows come and go.
import { ArrowDownAZ, Bot, ChevronRight, Ellipsis, GitBranch, GitFork, MessageCircleQuestionMark, Pin, PinOff, Plus, Settings, Trash2 } from '../ui/icons.js'
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, useId, useTemplateRef, watch } from 'vue'
import { titleFromEngine } from '../engine-words.js'
import { tint } from '../projects/colours.js'
import { orderWith, stepped } from '../projects/order.js'
import { arrange, byName, ordered, pin } from '../projects/projects.js'
import { attempt, state } from '../store.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { startMove } from './arrange.js'
import { ended } from './attention.js'
import { startDrag } from './drag.js'
import { layout, open, openAside, tabOf } from './layout.js'
import { menu, openMenu } from './menu.js'
import { talkOf } from './same.js'
import { ago, lookOf } from './states.js'
import { iconOf } from '../projects/icons.js'

const props = defineProps({
  /** Of chats.js. */
  rows: { type: Array, required: true },
  label: { type: String, required: true },
  /** Without projects. */
  flat: Boolean,
  /** The person can put the projects in another order. Not while only some of them are shown. */
  movable: Boolean,
})
const emit = defineEmits(['fold'])

const t = words({
  en: { more: 'More', menu: 'Menu of {name}', start: 'New chat in {name}', pinned: 'Pinned', pin: 'Pin the project', unpin: 'Unpin the project', edit: 'Project settings', byName: 'Sort projects by name', removeProject: 'Delete the project', open: 'Open', side: 'Open to the side', window: 'Open in a new window', rename: 'Rename', remove: 'Remove', copy: 'in a separate copy', fork: 'Fork', forkOf: 'Fork of: {title}' },
  ko: { more: '더 보기', menu: '{name} 메뉴', start: '{name}에서 새 채팅', pinned: '고정함', pin: '프로젝트 고정', unpin: '프로젝트 고정 풀기', edit: '프로젝트 설정', byName: '이름순으로 정렬', removeProject: '프로젝트 삭제', open: '열기', side: '옆에 열기', window: '새 창에서 열기', rename: '이름 바꾸기', remove: '지우기', copy: '워크트리에서 작업', fork: '포크', forkOf: '갈라 나온 채팅: {title}' },
})

const HIGH = 32
const id = useId()
const list = useTemplateRef('list')
const [top, height] = [ref(0), ref(0)]
const from = computed(() => Math.max(0, Math.floor(top.value / HIGH) - 6))
const drawn = computed(() => props.rows.slice(from.value, from.value + Math.ceil(height.value / HIGH) + 12).map((row, n) => ({ row, n: from.value + n, look: lookFor(row) })))
const watcher = new ResizeObserver(([entry]) => (height.value = entry.contentRect.height))
onMounted(() => watcher.observe(list.value))
onUnmounted(() => watcher.disconnect())

/** The row that the keys work on. */
const current = ref('')
const place = computed(() => props.rows.findIndex((row) => row.id === current.value))
const inUse = computed(() => {
  const at = tabOf(layout.active)?.at
  return at ? talkOf(at) : ''
})
watch(inUse, (chat) => chat && (current.value = chat), { immediate: true })

function go(n) {
  const row = props.rows[Math.min(Math.max(n, 0), props.rows.length - 1)]
  if (!row) return
  current.value = row.id
  const y = props.rows.indexOf(row) * HIGH
  const box = list.value
  if (y < box.scrollTop) box.scrollTop = y
  else if (y + HIGH > box.scrollTop + box.clientHeight) box.scrollTop = y + HIGH - box.clientHeight
}

/** A question on the side opens beside its chat, where it was asked. */
const show = (card, where = 'here') => (card.kind === 'side' && state.cards[card.parent] && where === 'here' ? openAside({ chat: card.parent, side: card.id }) : open({ pane: 'chat', chat: card.id }, { where }))
const ofChat = (card) => [
  { label: t('open'), keys: 'Enter', run: () => show(card) },
  { label: t('side'), keys: 'Ctrl+Enter', run: () => show(card, 'side') },
  { label: t('window'), run: () => show(card, 'window') },
  null,
  { label: t('rename'), keys: 'F2', run: () => (layout.dialog = { name: 'rename', chat: card.id }) },
  { label: t('remove'), keys: 'Delete', danger: true, run: () => (layout.dialog = { name: 'remove', chat: card.id }) },
]
const ofProject = ({ folder, pinned }) => [
  { label: t(pinned ? 'unpin' : 'pin'), icon: pinned ? PinOff : Pin, run: () => attempt(() => pin(folder, !pinned)) },
  { label: t('edit'), icon: Settings, run: () => (layout.dialog = { name: 'project', folder }) },
  ...(ordered.value ? [{ label: t('byName'), icon: ArrowDownAZ, run: () => attempt(byName) }] : []),
  null,
  { label: t('removeProject'), icon: Trash2, danger: true, run: () => (layout.dialog = { name: 'removeProject', folder }) },
]
function showMenu(event, row) {
  // The keys that follow are for the same row.
  current.value = row.id
  openMenu(event, row.kind === 'chat' ? t('more') : t('menu', row), row.kind === 'chat' ? ofChat(row.card) : ofProject(row), row.id)
}
const use = (row, where) => (row.kind === 'chat' ? show(row.card, where) : emit('fold', row.folder))

function press(event) {
  // On a button of a row, Enter presses the button. With the other keys the keyboard goes back to the list.
  if (event.key === 'Enter' && event.target !== list.value) return
  const row = props.rows[place.value]
  if (event.altKey && ['ArrowUp', 'ArrowDown'].includes(event.key)) {
    event.preventDefault()
    if (props.movable && row?.kind === 'folder') step(row, event.key === 'ArrowUp' ? -1 : 1)
    return list.value.focus()
  }
  const page = Math.floor(height.value / HIGH) - 1
  const moves = { ArrowDown: place.value + 1, ArrowUp: place.value - 1, Home: 0, End: props.rows.length, PageDown: place.value + page, PageUp: place.value - page }
  if (event.key in moves && !event.ctrlKey) go(moves[event.key])
  else if (!row) return
  else if (event.key === 'Enter') use(row, event.ctrlKey ? 'side' : 'here')
  else if (event.key === 'ArrowRight' && row.folded) emit('fold', row.folder)
  else if (event.key === 'ArrowLeft') {
    if (row.kind === 'folder') row.folded || emit('fold', row.folder)
    // To the row it belongs to.
    else go(props.rows.findLastIndex((other, n) => n < place.value && (other.kind === 'folder' || other.level < row.level)))
  } else if (event.key === 'F2') layout.dialog = row.kind === 'chat' ? { name: 'rename', chat: row.id } : { name: 'project', folder: row.folder }
  else if (event.key === 'Delete') layout.dialog = row.kind === 'chat' ? { name: 'remove', chat: row.id } : { name: 'removeProject', folder: row.folder }
  else return
  event.preventDefault()
  list.value.focus()
}

/** While a project is dragged: { folder, place }, see arrange.js. */
const moved = shallowRef(null)
let stop = () => {}
onUnmounted(() => stop())
const move = (event, { folder }) => (stop = startMove(event, {
  list: list.value,
  high: HIGH,
  rows: () => props.rows,
  folder,
  show: (now) => (moved.value = now && { folder, ...now }),
  drop: ({ before }) => attempt(() => arrange(() => orderWith(props.rows, folder, before))),
}))
const step = ({ id, folder }, by) => attempt(async () => {
  await arrange(() => stepped(props.rows, folder, by))
  await nextTick()
  if (current.value === id) go(place.value)
})

/** The key for the menu goes to the list, not to the row. */
function rowMenu(event) {
  const row = props.rows[place.value]
  const element = document.getElementById(`${id}-row-${place.value}`)
  if (row && element) showMenu({ type: 'key', currentTarget: element, preventDefault: () => event.preventDefault(), stopPropagation: () => event.stopPropagation() }, row)
}

function down(event, row) {
  current.value = row.id
  if (row.kind === 'chat') startDrag(event, { pane: 'chat', chat: row.id })
  else if (props.movable && !event.target.closest('button')) move(event, row)
}

// The list says how a chat stands with a dot alone. Its colour is that of the state, a ring asks for nothing, and it blinks
// while the model is at work. A side chat and a sub-agent keep the icon that says what they are.
const KIND = { side: MessageCircleQuestionMark, agent: Bot }
const RINGS = ['in_line']
const ARCS = ['reading', 'retrying', 'writing', 'running']
const QUIET = ['stopped', 'elsewhere']

function lookFor(row) {
  if (row.kind === 'folder') return { tip: row.folder, says: [row.name, row.pinned && t('pinned'), row.folded && row.count].filter(Boolean).join(', ') }
  const { card } = row
  const look = lookOf(card, ended[card.id])
  const question = Object.values(state.asks).find((ask) => ask.chat === card.id)?.title
  // Without news, the time says more than the word.
  const time = QUIET.includes(card.state) || (card.state === 'idle' && !ended[card.id]) ? ago(card.changed) : ''
  const origin = card.kind === 'fork' && (state.cards[card.parent] ? t('forkOf', state.cards[card.parent]) : t('fork'))
  const dot = !time && { ring: RINGS.includes(card.state), arc: ARCS.includes(card.state), asks: card.state === 'asking', fails: card.state === 'failed' }
  return { ...look, dot, time, tip: [card.title, origin, question ? `${look.word}: ${titleFromEngine(question)}` : look.word, card.copy_of ? `${card.folder} (${t('copy')})` : card.folder, new Date(card.changed).toLocaleString()].filter(Boolean).join('\n') }
}
</script>

<template>
  <div
    :id="flat ? null : 'chats'"
    ref="list"
    class="list"
    :class="{ moving: moved }"
    role="tree"
    tabindex="0"
    :aria-label="label"
    :aria-activedescendant="place >= from && place < from + drawn.length ? `${id}-row-${place}` : null"
    @scroll.passive="top = list.scrollTop"
    @keydown="press"
    @contextmenu="rowMenu"
    @focus="place < 0 && go(0)"
  >
    <div class="all" role="presentation" :style="{ height: `${rows.length * HIGH}px` }">
      <div
        v-for="{ row, n, look } in drawn"
        :id="`${id}-row-${n}`"
        :data-row="flat ? null : row.id"
        :key="row.id"
        class="row"
        :class="[row.kind, { current: row.id === current, under: row.level === 3, flat, held: moved && row.folder === moved.folder, bare: row.card && !KIND[row.card.kind] }]"
        :style="[{ transform: `translateY(${n * HIGH}px)` }, row.kind === 'folder' && tint(row.colour)]"
        role="treeitem"
        :aria-label="look.says"
        :aria-level="flat ? 1 : (row.level ?? 1)"
        :aria-setsize="rows.length"
        :aria-posinset="n + 1"
        :aria-expanded="row.kind === 'folder' ? !row.folded : null"
        :aria-selected="row.id === inUse"
        :title="look.tip"
        @pointerdown="down($event, row)"
        @click="use(row, $event.ctrlKey ? 'side' : 'here')"
        @contextmenu="showMenu($event, row)"
      >
        <template v-if="row.kind === 'folder'">
          <span class="name">
            <span class="mark">
              <component :is="iconOf(row.icon)" class="own" :size="16" aria-hidden="true" />
              <ChevronRight class="arrow" :class="{ down: !row.folded }" :size="16" aria-hidden="true" />
            </span>
            <span class="clip">{{ row.name }}</span>
            <Pin v-if="row.pinned" :size="16" aria-hidden="true" />
            <span v-if="row.folded && row.count" class="more muted caption numbers">{{ row.count }}</span>
          </span>
          <!-- With Tab, the keyboard goes from the list to the buttons of its row. -->
          <Button class="muted" kind="quiet" size="small" :tabindex="row.id === current ? 0 : -1" :icon="Ellipsis" :label="t('menu', row)" aria-haspopup="menu" :aria-expanded="menu.of === row.id" @click="showMenu($event, row)" />
          <Button class="muted" kind="quiet" size="small" :tabindex="row.id === current ? 0 : -1" :icon="Plus" :label="t('start', row)" @click.stop="open({ pane: 'new', folder: row.folder })" />
        </template>
        <template v-else>
          <component :is="KIND[row.card.kind]" v-if="KIND[row.card.kind]" class="muted" :size="16" aria-hidden="true" />
          <span class="clip">{{ row.card.title }}</span>
          <template v-if="row.card.kind === 'fork'"><GitFork class="muted" :size="16" aria-hidden="true" /><span class="unseen">{{ t('fork') }}</span></template>
          <template v-if="row.card.copy_of"><GitBranch class="muted" :size="16" aria-hidden="true" /><span class="unseen">{{ t('copy') }}</span></template>
          <span class="more caption numbers muted"><span class="unseen">{{ look.word }}</span><i v-if="look.dot" class="dot" :class="look.dot" aria-hidden="true" />{{ look.time }}</span>
          <Button class="act" kind="quiet" size="small" tabindex="-1" :icon="Ellipsis" :label="t('more')" @pointerdown.stop @click="showMenu($event, row)" />
        </template>
      </div>
      <div v-if="moved?.place" class="drop" aria-hidden="true" :style="{ top: `clamp(0px, ${moved.place.row * HIGH - 1}px, 100% - 2px)` }" />
    </div>
  </div>
</template>

<style scoped>
.list {
  overflow: hidden auto;
  min-height: 0;
  padding: 0 var(--space-8);
}

.list:focus-visible {
  outline: none;
}

.all {
  position: relative;
}

.row {
  position: absolute;
  inset: 0 0 auto;
  height: 32px;
  user-select: none;
}

.chat {
  padding-inline-start: var(--space-24);
}

.under {
  padding-inline-start: var(--space-48);
}

.flat {
  padding-inline-start: var(--space-8);
}

/* Without an icon, a title starts where the name of its folder does. */
.chat.bare:not(.flat, .under) {
  padding-inline-start: var(--space-32);
}

.moving,
.moving * {
  cursor: grabbing;
}

.held {
  opacity: 0.5;
}

/* Where the dragged project will go. As thin and round as the bar between tabs. */
.drop {
  position: absolute;
  inset-inline: var(--space-8);
  height: 2px;
  border-radius: 1px;
  background: var(--color-accent);
  pointer-events: none;
}

/* The name and each button beside it have a ground of their own. */
.folder {
  gap: 0;
  padding: 0 var(--space-4) 0 0;
  border: 0;
}

.folder:hover {
  background: transparent;
}

.name {
  display: flex;
  flex: 1;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
  height: 100%;
  padding: 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  color: var(--tint-ink);
  font-weight: var(--weight-medium);
}

.name:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.name:hover,
.folder > [aria-expanded='true'] {
  background: var(--color-active);
}

.row > svg,
.name > svg {
  flex: none;
}

.list:focus-visible .current {
  outline: var(--border-thick) solid var(--color-focus);
}

.list:focus-visible .current,
.folder > button:focus-visible {
  outline-offset: -2px;
}

/* While the pointer or the keyboard is on the row of a project, the arrow that folds it stands where its icon is. */
.mark {
  display: grid;
  flex: none;
}

.mark > svg {
  grid-area: 1 / 1;
}

.arrow {
  opacity: 0;
  transition: transform var(--duration-fast) var(--ease-out);
}

.folder:hover .arrow,
.list:focus-visible .folder.current .arrow {
  opacity: 1;
}

.folder:hover .own,
.list:focus-visible .folder.current .own {
  opacity: 0;
}

.down {
  transform: rotate(90deg);
}

.more {
  flex: none;
  margin-inline-start: auto;
}

/* The button takes the place of the dot or the time, so nothing moves. */
.act {
  display: none;
  margin-inline: auto calc(-1 * var(--space-4));
}

.row:hover .act {
  display: inline-flex;
}

.row:hover .more {
  display: none;
}

.dot {
  display: inline-block;
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: currentColor;
}

.dot {
  color: var(--color-neutral-mark);
}

.asks {
  color: var(--color-warning-mark);
}

.fails {
  color: var(--color-danger-mark);
}

.ring,
.arc {
  background: none;
  box-shadow: inset 0 0 0 1.33px currentColor;
}

.arc {
  box-shadow: none;
  border: 1.33px solid currentColor;
  border-right-color: transparent;
  box-sizing: border-box;
  animation: turn 1s linear infinite;
}

@media (prefers-reduced-motion: reduce) {
  .arc {
    animation: none;
  }
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}
</style>
