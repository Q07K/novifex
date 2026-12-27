<script setup>
// The tree of a folder. A folder is read when it is opened, and only the rows that can be seen are drawn. The keyboard
// stays on the tree itself and `current` moves, because rows come and go.
import { ChevronRight, File, FileBraces, FileCode, FileImage, FileText } from '../ui/icons.js'
import { computed, onMounted, onUnmounted, ref, shallowRef, useId, useTemplateRef, watch } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { openMenu } from '../layout/menu.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { actsOn, dragPath, openAlone } from './acts.js'
import { languageOf } from './colours.js'
import { keepFresh } from './fresh.js'
import { openIn, setOpen } from './place.js'
import { t } from './texts.js'
import { above, moveTo, rowsOf, toAsk } from './tree.js'

const props = defineProps({
  folder: { type: String, required: true },
  /** The path of the file that is shown. */
  shown: { type: String, default: '' },
  chat: { type: String, default: '' },
  /** It gets the keyboard when the tab comes to the front. */
  first: Boolean,
})
const emit = defineEmits(['show', 'ready'])

const HIGH = 28
/** As many as the engine answers at once. */
const AT_ONCE = 300
/** Git is asked again after so many looks, because a commit changes no file. */
const TURNS = 5
const SIGNS = { new: 'N', changed: 'M', removed: 'D', moved: 'R', clash: '!' }

const listings = shallowRef({})
const marks = shallowRef({})
const problem = ref('')
const opened = computed(() => openIn(props.folder))
const rows = computed(() => (problem.value && !listings.value[''] ? [] : rowsOf({ listings: listings.value, open: opened.value, marks: marks.value })))

const isLike = (a, b) => JSON.stringify(a) === JSON.stringify(b)
let turn = 0
async function look(all) {
  const { folder } = props
  try {
    const paths = toAsk(opened.value)
    const found = []
    for (let n = 0; n < paths.length; n += AT_ONCE) found.push(...(await ask('files', 'list', { folder, paths: paths.slice(n, n + AT_ONCE) })))
    const news = found.filter((one) => !isLike(one, listings.value[one.path]))
    // Those of closed folders stay, so that nothing flickers when one is opened again.
    if (news.length) listings.value = { ...listings.value, ...Object.fromEntries(news.map((one) => [one.path, one])) }
    problem.value = ''
    if (all || news.length || ++turn % TURNS === 0) lookAtGit()
  } catch (error) {
    problem.value = error.message
  }
  emit('ready')
}
/** Not a part of `look`, because git can take seconds, and a folder that is opened must not wait for it. */
let git
let gitAgain = false
async function lookAtGit() {
  gitAgain = Boolean(git)
  if (git) return
  git = ask('files', 'marks', { folder: props.folder }).catch(() => ({}))
  const now = await git
  git = null
  if (!isLike(now, marks.value)) marks.value = now
  if (gitAgain) lookAtGit()
}
const again = keepFresh(look)

const id = useId()
const list = useTemplateRef('list')
const [top, height] = [ref(0), ref(0)]
const from = computed(() => Math.max(0, Math.floor(top.value / HIGH) - 6))
const drawn = computed(() => rows.value.slice(from.value, from.value + Math.ceil(height.value / HIGH) + 12).map((row, n) => ({ row, n: from.value + n })))
const watcher = new ResizeObserver(([entry]) => (height.value = entry.contentRect.height))
onMounted(() => watcher.observe(list.value))
onUnmounted(() => watcher.disconnect())

/** The row that the keys work on. */
const current = ref('')
const numberOf = (path) => rows.value.findIndex((row) => row.path === path)
const now = computed(() => numberOf(current.value))
function go(n) {
  if (!rows.value[n]) return
  current.value = rows.value[n].path
  const box = list.value
  const y = n * HIGH
  if (y < box.scrollTop) box.scrollTop = y
  else if (y + HIGH > box.scrollTop + box.clientHeight) box.scrollTop = y + HIGH - box.clientHeight
}

/** The path of a row that is to come into view as soon as it is there. */
let wanted = ''
function arrive() {
  const n = wanted && height.value ? numberOf(wanted) : -1
  if (n < 0) return
  wanted = ''
  go(n)
}
watch([rows, height], arrive, { flush: 'post' })
function reveal(path, isFolder = false) {
  const closed = [...above(path), ...(isFolder ? [path] : [])].filter((one) => !opened.value.includes(one))
  if (closed.length) {
    setOpen(props.folder, [...opened.value, ...closed])
    again()
  }
  wanted = path
  arrive()
}
watch(() => props.shown, (path) => path && reveal(path), { immediate: true, flush: 'post' })

function fold(path) {
  setOpen(props.folder, opened.value.includes(path) ? opened.value.filter((one) => one !== path) : [...opened.value, path])
  again()
}
const itOf = (row) => ({ folder: props.folder, path: row.path, isFolder: row.folder, chat: props.chat })
function use(row, alone) {
  if (row.note) return
  if (row.folder) fold(row.path)
  else if (alone) openAlone(itOf(row))
  else emit('show', row.path)
}

function press(event) {
  if (event.altKey || event.metaKey) return
  const row = rows.value[now.value]
  if (event.key === 'Enter' || event.key === ' ') row && use(row, event.ctrlKey)
  else {
    const move = !event.ctrlKey && moveTo(rows.value, now.value, event.key, Math.floor(height.value / HIGH) - 1)
    if (!move) return
    if (move.fold) fold(move.fold)
    else go(move.go)
  }
  event.preventDefault()
}

const menuOf = (row) => (row.gone ? actsOn(itOf(row)).slice(-2) : actsOn(itOf(row)))
/** The key for the menu goes to the tree, not to the row. */
function rowMenu(event) {
  const row = rows.value[now.value]
  const element = document.getElementById(`${id}-row-${now.value}`)
  if (row && !row.note && element) openMenu({ type: 'key', currentTarget: element, preventDefault: () => event.preventDefault(), stopPropagation: () => event.stopPropagation() }, row.name, menuOf(row))
}
function mouseMenu(event, row) {
  if (row.note) return event.preventDefault()
  current.value = row.path
  openMenu(event, row.name, menuOf(row))
}

function iconOf(name) {
  if (/\.(png|jpe?g|gif|webp|bmp|ico|avif|svg|fig)$/i.test(name)) return FileImage
  const language = languageOf(name)
  if (['json', 'yaml', 'ini'].includes(language)) return FileBraces
  if (language && language !== 'markdown') return FileCode
  return language || /\.txt$/i.test(name) ? FileText : File
}
const tipOf = (row) => [row.path, row.mark && t(row.mark), row.ignored && t('ignored')].filter(Boolean).join('\n')
const textOf = (row) => (row.note === 'why' ? fromEngine(row.why) : t(row.note))

defineExpose({ reveal, focus: () => list.value.focus({ preventScroll: true }) })
</script>

<template>
  <div class="tree">
    <Banner v-if="problem" class="problem" tone="danger" :text="problem"><Button size="small" @click="again">{{ t('again') }}</Button></Banner>
    <div
      ref="list"
      class="list"
      role="tree"
      tabindex="0"
      :data-keyboard="first ? '' : null"
      :aria-label="t('tree')"
      :aria-activedescendant="now >= from && now < from + drawn.length ? `${id}-row-${now}` : null"
      @scroll.passive="top = list.scrollTop"
      @keydown="press"
      @contextmenu="rowMenu"
      @focus="now < 0 && go(0)"
    >
      <div class="all" role="presentation" :style="{ height: `${rows.length * HIGH}px` }">
        <div
          v-for="{ row, n } in drawn"
          :id="`${id}-row-${n}`"
          :key="row.path"
          class="entry"
          :class="[row.mark, { current: row.path === current, muted: row.ignored || row.note, note: row.note, gone: row.gone }]"
          :style="{ top: `${n * HIGH}px`, '--level': row.level - 1 }"
          role="treeitem"
          :aria-level="row.level"
          :aria-setsize="row.of"
          :aria-posinset="row.place"
          :aria-expanded="row.folder ? row.open : null"
          :aria-selected="row.path === shown"
          :title="row.note ? textOf(row) : tipOf(row)"
          :draggable="!row.note && !row.gone"
          @dragstart="dragPath($event, folder, row.path, row.folder)"
          @mousedown="current = row.path"
          @click="use(row, $event.ctrlKey)"
          @dblclick="row.folder || use(row, true)"
          @contextmenu="mouseMenu($event, row)"
        >
          <span v-if="row.note" class="clip">{{ textOf(row) }}</span>
          <template v-else>
            <ChevronRight v-if="row.folder" class="arrow" :class="{ down: row.open }" :size="16" aria-hidden="true" />
            <component :is="iconOf(row.name)" v-else :size="16" aria-hidden="true" />
            <span class="clip name">{{ row.name }}</span>
            <span v-if="row.ignored" class="unseen">{{ t('ignored') }}</span>
            <span v-if="row.mark && !row.folder" class="sign caption" aria-hidden="true">{{ SIGNS[row.mark] }}</span>
            <span v-if="row.mark" class="unseen">{{ t(row.mark) }}</span>
            <template v-else-if="row.dot"><span class="unseen">{{ t('dot') }}</span></template>
            <span v-if="row.folder && (row.mark || row.dot)" class="dot" aria-hidden="true" />
          </template>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tree {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
}

.problem {
  margin: 0 var(--space-8) var(--space-8);
  flex-wrap: wrap;
}

/* The list is narrow, so the button gets a row of its own. */
.problem :deep(p) {
  flex-basis: calc(100% - var(--space-24));
}

.list {
  grid-row: 2;
  overflow: hidden auto;
  padding: 0 var(--space-8) var(--space-8);
}

.list:focus-visible {
  outline: none;
}

.all {
  position: relative;
}

.entry {
  position: absolute;
  inset-inline: 0;
  display: flex;
  align-items: center;
  gap: var(--space-4);
  height: 28px;
  padding-inline: calc(var(--space-4) + var(--level) * var(--space-12)) var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  user-select: none;
}

.entry:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.entry:not(.note, [aria-selected='true']):hover {
  background: var(--color-hover);
}

.entry[aria-selected='true'] {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}

.list:focus-visible .current {
  outline: var(--border-thick) solid var(--color-focus);
  outline-offset: -2px;
}

.entry > svg {
  flex: none;
  color: var(--color-text-muted);
}

.name {
  flex: 1;
}

/* The level of a note is that of the files next to it. */
.note {
  padding-inline-start: calc(var(--space-24) + var(--level) * var(--space-12));
  animation: appear var(--duration-normal) 300ms both;
}

@keyframes appear {
  from {
    opacity: 0;
  }
}

.arrow {
  transition: transform var(--duration-fast) var(--ease-out);
}

.down {
  transform: rotate(90deg);
}

.new {
  --tone: var(--color-success);
}

.changed {
  --tone: var(--color-warning);
  --mark: var(--color-warning-mark);
}

.moved {
  --tone: var(--color-info);
}

.removed,
.clash {
  --tone: var(--color-danger);
  --mark: var(--color-danger-mark);
}

.sign {
  flex: none;
  width: var(--space-16);
  text-align: center;
  font-weight: var(--weight-semibold);
}

.sign,
.entry:is(.new, .changed, .moved, .removed, .clash) > .name {
  color: var(--tone);
}

.gone > .name {
  text-decoration: line-through;
}

.dot {
  flex: none;
  width: 8px;
  height: 8px;
  margin-inline: var(--space-4);
  border-radius: var(--radius-full);
  background: var(--mark, var(--tone, var(--color-warning-mark)));
}
</style>
