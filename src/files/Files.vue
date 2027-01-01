<script setup>
// The files of a folder: the tree at the left and the file that is open at the right, or one of them where there is little
// room. Nothing here changes a file.
import { AppWindow, ArrowLeft, Ellipsis, FileX, FolderOpen, MessageCirclePlus, PanelLeft, Search as Find, WrapText } from '../ui/icons.js'
import { computed, nextTick, reactive, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { drawing } from '../chat/svg.js'
import { open } from '../layout/layout.js'
import { unsavedWhile } from '../layout/unsaved.js'
import { panes } from '../panes.js'
import FilePath from '../projects/FilePath.vue'
import InCopy from '../projects/InCopy.vue'
import Place from '../projects/Place.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { actsOn, openAlone, toChat } from './acts.js'
import { useFile } from './file.js'
import { kindOf } from './kinds.js'
import { showFile } from './open.js'
import { place } from './place.js'
import Search from './Search.vue'
import Shown from './Shown.vue'
import { t } from './texts.js'
import Tree from './Tree.vue'

const props = defineProps({ at: { type: Object, required: true } })
const folder = computed(() => props.at.folder ?? '')
const chat = computed(() => props.at.chat ?? '')
/** Where there is room for only one of them: "tree" or "file". */
const front = ref(props.at.path ? 'file' : 'tree')
const tree = useTemplateRef('tree')
const search = useTemplateRef('search')
const shown = useTemplateRef('shown')
const right = useTemplateRef('right')

const { content, gone, problem, slow, again } = useFile(() => props.at, async (path) => {
  // A link can lead to a folder. The file that was read stays, unless it has become this folder.
  const before = content.value?.path ?? ''
  Object.assign(props.at, { path: before === path ? '' : before, line: 0 })
  // There is no list in here. The tab that has one does the same as this function.
  if (props.at.alone) return showFile({ folder: folder.value, path, chat: chat.value }, { where: 'here' })
  front.value = 'tree'
  // The tree goes to the file first.
  await nextTick()
  if (path !== '.') tree.value?.reveal(path, true)
})
/** Such an SVG would block the app, see svg.js. Its source can still be read. */
const isHeavy = computed(() => Boolean(content.value) && kindOf(content.value) === 'svg' && drawing(content.value.what.text.text).problem === 'svgHeavy')
const kind = computed(() => content.value && (isHeavy.value ? 'text' : kindOf(content.value)))
const isDrawn = computed(() => ['svg', 'markdown', 'html'].includes(kind.value))

/** {line}: where to go in the file. A new object goes there again. */
const goal = shallowRef(null)
/** Only the source has lines, so a way to one of them leads there. */
const wantsLine = ref(false)
const source = computed({
  get: () => wantsLine.value || place.source.includes(kind.value),
  set(on) {
    wantsLine.value = false
    place.source = [...place.source.filter((one) => one !== kind.value), ...(on ? [kind.value] : [])]
  },
})
const isCode = computed(() => Boolean(content.value) && (kind.value === 'text' || (isDrawn.value && source.value)))
let turn = 0
async function goTo({ path = '', line = 0 }) {
  const now = ++turn
  wantsLine.value = line > 0
  goal.value = null
  const fresh = again()
  // It is a line of the file as it is now. The text here may be older, because nobody looks while the tab is hidden.
  if (line && content.value?.path === path) await fresh.then(nextTick)
  if (now === turn) goal.value = { line }
}
goTo(props.at)

/** When the list gave way to the file, in a narrow pane. */
let gaveWay = 0
/** The second click of a double click on a row, which finds the file in the place of the list. */
function second(event) {
  if (event.detail !== 2 || event.timeStamp - gaveWay > 500) return
  event.preventDefault()
  event.stopPropagation()
  openAlone(it.value)
}
async function show(path, line = 0) {
  Object.assign(props.at, { path, line })
  goTo(props.at)
  front.value = 'file'
  await nextTick()
  // In a narrow pane the list is gone, and the keyboard goes on in the file.
  if (right.value.contains(document.activeElement) || document.activeElement?.checkVisibility()) return
  gaveWay = performance.now()
  right.value.focus({ preventScroll: true })
  shown.value?.focus()
}
// The file was not there yet when the keyboard came.
watch(content, async () => {
  await nextTick()
  if (document.activeElement === right.value) shown.value?.focus()
})
// `open` of layout.js was called for this tab: another file, the same line again, or only the list.
watch(() => props.at, (now, before) => {
  if (now.path) {
    goTo(now)
    front.value = 'file'
  } else {
    Object.assign(now, { path: before.path, line: before.line })
    front.value = 'tree'
    again()
  }
})
async function toTree() {
  front.value = 'tree'
  await nextTick()
  if (!search.value?.comeBack()) tree.value.focus()
}

/** Comments that were begun, by the path of their file. */
const writing = reactive({})
unsavedWhile(() => Object.values(writing).some((comment) => comment?.note.trim()))

const it = computed(() => ({ folder: folder.value, path: props.at.path, isFolder: false, chat: chat.value }))
const acts = computed(() => [
  ...(kind.value === 'html' ? [{ label: t('openPreview'), icon: AppWindow, run: preview }, null] : []),
  // The key for a tab of its own works in the list alone.
  ...actsOn(it.value).filter((item) => !props.at.alone || item?.label !== t('alone')).map((item) => item && { ...item, keys: '' }),
])
/** In a narrow pane, the buttons stand in the menu, or the name of the file would have no room. */
const all = computed(() => [
  ...(isDrawn.value ? [{ label: t('drawn'), checked: !source.value, run: () => (source.value = false) }, { label: t('source'), checked: source.value, run: () => (source.value = true) }, null] : []),
  ...(isCode.value ? [{ label: t('inFile'), icon: Find, run: () => shown.value.find() }, { label: t('wrap'), checked: place.wrap, run: () => (place.wrap = !place.wrap) }, null] : []),
  ...acts.value,
])
const preview = () => open({ pane: 'preview', folder: folder.value, path: props.at.path, chat: chat.value || undefined })

// The browser below has these keys, too, and would search in the whole window.
function key(event) {
  if (event.altKey || event.metaKey) return
  if (event.code === 'KeyF' && event.ctrlKey && !event.shiftKey) {
    if (isCode.value && !event.target.closest('.side')) shown.value?.find()
    else if (!props.at.alone) search.value?.focus()
  } else if (event.key === 'F3' && !event.ctrlKey) isCode.value && shown.value?.findNext(event.shiftKey ? -1 : 1)
  else return
  event.preventDefault()
}

// The width of the list
const [NARROWEST, WIDEST, STEP] = [160, 480, 24]
const setWidth = (width) => (place.width = Math.round(Math.min(Math.max(width, NARROWEST), WIDEST)))
const columns = useTemplateRef('columns')
function drag(event) {
  if (event.button !== 0) return
  const line = event.currentTarget
  line.setPointerCapture(event.pointerId)
  const move = ({ clientX }) => setWidth(clientX - columns.value.getBoundingClientRect().left)
  const end = () => line.removeEventListener('pointermove', move)
  line.addEventListener('pointermove', move)
  for (const name of ['pointerup', 'pointercancel']) line.addEventListener(name, end, { once: true })
}
function size(event) {
  const step = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key]
  if (step) setWidth(place.width + step)
}
const ready = ref(false)
</script>

<template>
  <Pane class="files" :class="[`front-${front}`, { alone: at.alone, folded: !place.tree }]" :title="panes.files.title(at)" fixed :aria-busy="front === 'tree' ? !ready : !content && !gone && !problem" @keydown="key">
    <template v-if="at.alone" #title><FilePath :folder="folder" :path="at.path" /></template>
    <template v-else #title>
      <Button class="first wide" kind="quiet" :icon="PanelLeft" :label="t(place.tree ? 'hideTree' : 'showTree')" :aria-expanded="place.tree" @click="place.tree = !place.tree" />
      <Button class="first narrow" kind="quiet" :icon="ArrowLeft" :label="t('back')" @click="toTree" />
      <template v-if="at.path">
        <h3 class="path of-file" :title="at.path"><bdi>{{ at.path }}</bdi></h3>
        <InCopy class="of-file" :folder="folder" />
      </template>
      <Place class="of-tree" :folder="folder" />
    </template>
    <template #buttons>
      <div v-if="content && !slow" class="of-file tools">
        <template v-if="isCode">
          <Button kind="quiet" :icon="Find" :label="t('inFile')" @click="shown.find()" />
          <Button kind="quiet" class="toggle" :icon="WrapText" :label="t('wrap')" :aria-pressed="place.wrap" @click="place.wrap = !place.wrap" />
        </template>
        <div v-if="isDrawn" class="ways" role="group" :aria-label="t('ways')">
          <Button kind="quiet" class="toggle" :aria-pressed="!source" @click="source = false">{{ t('drawn') }}</Button>
          <Button kind="quiet" class="toggle" :aria-pressed="source" @click="source = true">{{ t('source') }}</Button>
        </div>
        <Button v-if="kind === 'html'" kind="quiet" class="wide" :icon="AppWindow" :title="t('openPreviewHint')" @click="preview">{{ t('openPreview') }}</Button>
        <Button kind="quiet" class="wide" :icon="MessageCirclePlus" :label="t('toChat')" @click="toChat(it)" />
        <span><Menu :label="t('moreActs')" :icon="Ellipsis" :items="acts" /></span>
        <span class="tight"><Menu :label="t('moreActs')" :icon="Ellipsis" :items="all" /></span>
      </div>
    </template>

    <div ref="columns" class="columns" :style="{ '--width': `${place.width}px` }">
      <div v-if="!at.alone" class="side">
        <Search ref="search" :folder="folder" :shown="at.path" :chat="chat" @show="show">
          <Tree ref="tree" :first="front === 'tree'" :folder="folder" :shown="at.path" :chat="chat" @show="show" @ready="ready = true" />
        </Search>
        <!-- Without `prevent` the browser would drag the row of the tree that comes under the mouse. -->
        <div class="line" role="separator" tabindex="0" aria-orientation="vertical" :aria-label="t('width')" :aria-valuenow="place.width" :aria-valuemin="NARROWEST" :aria-valuemax="WIDEST" @mousedown.prevent @pointerdown="drag" @keydown="size" @dblclick="place.width = 240" />
      </div>
      <section ref="right" class="right" tabindex="-1" :data-keyboard="isCode ? null : ''" :aria-label="at.path || t('unopened')" @mousedown.capture="second">
        <div v-if="problem" class="word"><Banner tone="danger" :text="problem"><Button size="small" @click="again">{{ t('again') }}</Button></Banner></div>
        <p v-if="slow" class="word muted" role="status">{{ t('loading') }}</p>
        <Shown
          v-else-if="content" ref="shown" v-model:writing="writing[content.path]" :folder="folder" :content="content" :kind="kind" :heavy="isHeavy" :source="source" :wrap="place.wrap" :paper="!at.alone"
          :goal="content.path === at.path ? goal : null" :chat="chat" :gone="gone" @show="show"
        />
        <Empty v-else-if="gone" :icon="FileX" :title="t('goneNew')" :text="t('goneNewText', { path: at.path })" />
        <Empty v-else-if="!at.path" :icon="FolderOpen" :title="t('unopened')" :text="t('unopenedText')"><Button v-if="!place.tree" class="wide" :icon="PanelLeft" @click="place.tree = true">{{ t('showTree') }}</Button></Empty>
      </section>
    </div>
  </Pane>
</template>

<style scoped>
.files {
  container-type: inline-size;
}

.first {
  margin-inline-start: calc(-1 * var(--space-8));
}

/* The end of a path says more than its start. */
.path {
  min-width: 0;
  overflow: hidden;
  direction: rtl;
  font: var(--text-heading);
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tools,
.ways {
  display: flex;
  gap: var(--space-4);
}

.toggle[aria-pressed='true'] {
  background: var(--tint-picked);
}

.columns {
  display: grid;
  /* Where the sheet starts: right beside the tree, or a little in from the edge of the pane. */
  --start: 0px;
  grid-template-columns: min(var(--width), 60cqi) minmax(0, 1fr);
  height: 100%;
}

.alone .columns,
.folded .columns {
  --start: var(--space-16);
  grid-template-columns: minmax(0, 1fr);
}

.side {
  position: relative;
  min-width: 0;
  min-height: 0;
}

/* It lies on the straight part of the edge of the sheet. */
.line {
  position: absolute;
  inset: var(--space-12) -4px 28px auto;
  z-index: 3;
  width: 8px;
  cursor: col-resize;
  touch-action: none;
}

.line:hover,
.line:active,
.line:focus-visible {
  background: linear-gradient(to right, transparent 3px, var(--color-accent) 3px 5px, transparent 5px);
  outline: none;
}

.right {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  min-height: 0;
}

.right > :not(.word) {
  grid-row: 2;
}

.right:focus-visible {
  outline: none;
}

.word {
  padding: var(--space-16);
}

.tight,
.narrow,
.of-file ~ .of-tree {
  display: none;
}

@container (min-width: 640px) {
  .folded .side {
    display: none;
  }
}

/* One after the other */
@container (max-width: 639.98px) {
  .wide,
  .front-tree .of-file,
  .front-file .of-tree,
  .front-file .side,
  .front-tree .right,
  .line {
    display: none;
  }

  .front-tree .of-tree {
    display: flex;
  }

  .front-file .narrow {
    display: inline-flex;
  }

  .alone .narrow {
    display: none;
  }

  .columns {
    --start: var(--space-16);
    grid-template-columns: minmax(0, 1fr);
  }
}

@container (max-width: 439.98px) {
  .tools > * {
    display: none;
  }

  .tools > .tight {
    display: inline;
  }
}
</style>
