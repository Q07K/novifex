<script setup>
// The open design: tools, canvas, layers and details. The engine of the canvas is OpenPencil; everything around it is ours.
import { CanvasRoot, CanvasSurface } from '@open-pencil/vue/canvas'
import { useCanvasDrop } from '@open-pencil/vue/canvas/drop'
import { useEditorCommands } from '@open-pencil/vue/editor/commands'
import { useEditorKeyboard } from '@open-pencil/vue/editor/keyboard'
import {
  Circle, CircleCheck, Copy, Ellipsis, Frame, Hand, Layers as LayersIcon, List, LoaderCircle, MessageCirclePlus, MessageCircle, Minus, MousePointer2,
  OctagonX, Pencil, Redo2, SlidersHorizontal, Square, Trash2, Type, Undo2,
} from '../ui/icons.js'
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { fromEngine } from '../engine-words.js'
import { inApp, openOutside } from '../host.js'
import { unanswered } from '../comments/rules.js'
import { catchUp, progressOf } from '../comments/sent.js'
import { open } from '../layout/layout.js'
import { addPiece, startDrag } from '../pieces.js'
import FilePath from '../projects/FilePath.vue'
import { nameOf } from '../projects/projects.js'
import { attempt, notice } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { commentThreadNumbers } from '@open-pencil/scene-graph/comments'
import Before from './Before.vue'
import { useClipboard } from './clipboard.js'
import Comments from './Comments.vue'
import { chatFor, collect } from './comments.js'
import Details from './Details.vue'
import Layers from './Layers.vue'
import { layerPiece } from './piece.js'
import { COMMENT, TOOLS } from './session.js'
import { said } from './threads.js'
import { t } from './words.js'

const props = defineProps({ session: { type: Object, required: true }, at: { type: Object, required: true } })
const emit = defineEmits(['another'])

const ICONS = { SELECT: MousePointer2, HAND: Hand, FRAME: Frame, RECTANGLE: Square, ELLIPSE: Circle, LINE: Minus, PENCIL: Pencil, TEXT: Type }
/** Below this width a list lies over the drawing, and only one is open. The same as in the styles below. */
const ROOMY = 840
/** Below this, the bars keep only what is needed all the time. The rest is in the menu. */
const TIGHT = 560

const { session } = props
const { editor } = session
const { state } = editor
const { commands } = useEditorCommands()

const board = useTemplateRef('board')
const paper = useTemplateRef('paper')
const surface = shallowRef(null)
const failed = ref('')
const isReady = ref(false)
/** The canvas got the keyboard through the mouse, so it needs no ring around it. */
const pointed = ref(false)
/** The person last used something in here. The focus alone does not tell: it is lost when a layer in the list is deleted. */
let here = false
const notePlace = ({ target }) => (here = !!board.value?.contains(target) || !!target.matches?.('[data-canvas-text-input]'))
const inside = () => here && !session.past
for (const name of ['focusin', 'pointerdown']) {
  document.addEventListener(name, notePlace, true)
  onUnmounted(() => document.removeEventListener(name, notePlace, true))
}

useEditorKeyboard({
  active: inside,
  // Tab moves on through the page as everywhere. Menus and lists have their own keys.
  ignore: (event) => event.key === 'Tab' || !!event.target.closest?.('[popover], select')
    || (/^Arrow|^Enter$/.test(event.key) && !!event.target.closest?.('[role="tree"]')),
  shortcuts: [{ id: 'save', keys: 'Mod+S', global: true, run: () => session.finish() }],
})
useCanvasDrop(surface, editor)
useClipboard(editor, inside)

const selected = computed(() => {
  state.sceneVersion
  return [...state.selectedIds].filter((id) => editor.graph.getNode(id))
})
const what = computed(() => {
  if (selected.value.length !== 1) return t('several', { n: selected.value.length })
  const { name, type } = editor.graph.getNode(selected.value[0])
  const kind = { FRAME: 'frame', TEXT: 'text', RECTANGLE: 'rectangle', ELLIPSE: 'ellipse', LINE: 'line', VECTOR: 'vector', GROUP: 'group' }[type]
  return kind && t(kind) !== name ? `${name} · ${t(kind)}` : name
})

const saving = computed(() => {
  if (session.problem || session.conflict || session.gone || session.home) return { tone: 'danger', icon: OctagonX, text: t('unsaved') }
  return session.dirty ? { tone: 'plain', icon: LoaderCircle, text: t('saving') } : { tone: 'plain', icon: CircleCheck, text: t('saved') }
})

/** From a copy that was removed to the project. Nothing can be written to the old place any more. */
function goHome(path) {
  session.dirty = false
  Object.assign(props.at, { folder: session.home.folder, path })
}
const saveHome = () => attempt(async () => goHome(await session.saveIn(session.home.folder)))

/** The file is gone, and the person does not want it back. If it comes back all the same, it is read anew: what was changed here is over. */
function drop() {
  session.settle()
  Object.assign(session, { dirty: false, bytes: null })
  emit('another')
}

function toChat() {
  const { chat, folder } = props.at
  addPiece(chat || 'new', layerPiece(session, selected.value))
  open(chat ? { pane: 'chat', chat } : { pane: 'new', folder: folder || session.folder }, { where: 'side' })
}

// Comments
const comments = useTemplateRef('comments')
const commenting = computed(() => [state.activeTool, session.under].includes(COMMENT) && !session.past)
watch(commenting, (on) => on || (editor.setHoveredNode(null), (session.comment = null)))
const threads = computed(() => session.threads.filter(({ deleted }) => !deleted))
const numbers = computed(() => commentThreadNumbers(session.threads))
const openThreads = computed(() => threads.value.filter(({ resolved }) => !resolved))
const left = computed(() => openThreads.value.filter((thread) => !progressOf(thread.id) && unanswered(said(thread)).length))
// A list that lies over the drawing would lie over the box, too.
watch(() => session.comment, (now) => now && (over.value = ''))
function comment(on = !commenting.value) {
  editor.setTool(on ? COMMENT : 'SELECT')
  if (on) surface.value.focus({ preventScroll: true })
}
async function writeOn(id) {
  comment(true)
  await nextTick()
  comments.value.write(editor.graph.getNode(id))
}
const showThread = ({ id, pageId, nodeId }) => attempt(async () => {
  if (pageId !== state.currentPageId && editor.graph.getNode(pageId)) await editor.switchPage(pageId)
  comment(true)
  if (editor.graph.getNode(nodeId)) {
    editor.select([nodeId])
    editor.zoomToSelection()
    editor.clearSelection()
  }
  session.comment = { thread: id }
})
const threadItems = computed(() => [
  ...openThreads.value.map((thread) => ({ label: `${numbers.value.get(thread.id)}. ${thread.text}`, icon: MessageCircle, run: () => showThread(thread) })),
  ...threads.value.filter(({ resolved }) => resolved).map((thread) => ({ label: `${numbers.value.get(thread.id)}. ${t('solved', { text: thread.text })}`, icon: CircleCheck, run: () => showThread(thread) })),
  ...(left.value.length ? [null, { label: t('collectAll', { n: left.value.length }), icon: MessageCirclePlus, run: () => attempt(() => collect(session, chatFor(session, props.at.chat), left.value.map(({ id }) => id))) }] : []),
])

const command = (id, label, icon, more) => ({ label: t(label), icon, disabled: !commands[id].enabled.value, run: commands[id].run, ...more })
const layerItems = computed(() => [
  command('selection.duplicate', 'duplicate', Copy),
  command('selection.group', 'group'),
  command('selection.ungroup', 'ungroup'),
  null,
  command('selection.bringToFront', 'front'),
  command('selection.sendToBack', 'back'),
  null,
  command('selection.delete', 'delete', Trash2, { danger: true }),
])
const middle = () => Object.values(editor.getViewportSize()).map((length) => length / 2)
const versions = computed(() => ['before', 'after'].map((name) => ({ name, on: session.past === (name === 'before'), go: () => (session.past = name === 'before') })))
const zoomItems = computed(() => [
  { label: t('zoomIn'), run: () => editor.applyZoom(-100, ...middle()) },
  { label: t('zoomOut'), run: () => editor.applyZoom(100, ...middle()) },
  { label: '100%', run: () => editor.zoomTo100() },
  null,
  { label: t('zoomAll'), run: () => editor.zoomToFit() },
  { label: t('zoomSelection'), disabled: !selected.value.length, run: () => editor.zoomToSelection() },
])
const moreItems = computed(() => [
  ...(tight.value && hasPast.value ? [...versions.value.map(({ name, on, go }) => ({ label: t(name), checked: on, run: go })), null] : []),
  ...(tight.value ? [
    { label: t('undo'), icon: Undo2, keys: 'Ctrl+Z', disabled: session.past, run: () => step('undoAction') },
    { label: t('redo'), icon: Redo2, keys: 'Ctrl+Y', disabled: session.past, run: () => step('redoAction') },
    null,
    ...zoomItems.value,
    null,
  ] : []),
  { label: t('save'), keys: 'Ctrl+S', disabled: !session.dirty, run: () => session.finish() },
  { label: t('another'), run: () => emit('another') },
  ...(inApp ? [{ label: t('showFile'), run: () => attempt(() => openOutside(`${session.folder}/${session.path}`)) }] : []),
])

/** Their engine refuses some edits by throwing, for example on layers of a library. */
function step(action) {
  try {
    editor[action]()
  } catch (error) {
    notice(error.message)
  }
}

const roomy = ref(true)
const tight = ref(false)
/** The list that lies over the drawing: "layers", "details" or "". */
const over = ref('')
const isOpen = (list) => (roomy.value ? session.lists[list] : over.value === list)
function toggle(list) {
  if (roomy.value) session.lists[list] = !session.lists[list]
  else over.value = isOpen(list) ? '' : list
}
function measure() {
  const { clientWidth: width } = board.value
  if (!width) return
  roomy.value = width >= ROOMY
  tight.value = width < TIGHT
}
/** The middle of the view stays in the middle, or a smaller pane could show nothing of the design. */
function center() {
  const { clientWidth: width, clientHeight: height } = paper.value
  if (!width) return
  const { size } = session
  session.size = { width, height }
  if (!size) return
  state.panX += (width - size.width) / 2
  state.panY += (height - size.height) / 2
  editor.requestRepaint()
}
const watchers = [new ResizeObserver(measure), new ResizeObserver(center)]
onUnmounted(() => watchers.forEach((one) => one.disconnect()))

function ready() {
  if (!session.drawn) editor.zoomToFit()
  session.drawn = true
  isReady.value = true
}

function takeBack() {
  session.past = false
  editor.undoAction()
}
/** Undo leads back to the design before the request only while nothing came after it. */
const canTakeBack = computed(() => {
  state.sceneVersion
  return editor.undo.peekUndo()?.coalesceKey === session.before?.order
})
const hasPast = computed(() => session.before && !session.before.undone)

onMounted(() => {
  catchUp(session.key)
  surface.value = board.value.querySelector('canvas')
  measure()
  watchers[0].observe(board.value)
  watchers[1].observe(paper.value)
})
</script>

<template>
  <Pane :title="session.path" fixed :aria-busy="!isReady && !failed">
    <template #title><FilePath :folder="session.folder" :path="session.path" /></template>
    <template #buttons>
      <Badge :tone="saving.tone" :icon="saving.icon" role="status" :title="saving.text"><span :class="{ unseen: tight }">{{ saving.text }}</span></Badge>
      <div v-if="hasPast && !tight" class="versions" role="group" :aria-label="t('version')">
        <Button v-for="{ name, on, go } in versions" :key="name" kind="quiet" :aria-pressed="on" @click="go">{{ t(name) }}</Button>
      </div>
      <Button class="comment" :icon="MessageCirclePlus" :label="t('commentLayer')" :title="t(commenting ? 'endComments' : 'commentKey')" :aria-pressed="commenting" :disabled="session.past" @click="comment()" />
      <Menu v-if="threads.length" :label="t('allComments')" :items="threadItems">
        <template #button="{ props: button }"><Button v-bind="button" kind="quiet" class="numbers" :icon="List" :title="t('allComments')"><span class="unseen">{{ t('allComments') }} </span>{{ openThreads.length || '' }}</Button></template>
      </Menu>
      <Menu :label="t('more')" :icon="Ellipsis" :items="moreItems" />
    </template>

    <div ref="board" class="board">
      <Banner v-if="session.home" class="message" tone="warning" :text="t('copyGone')">
        <Button v-if="session.home.has" @click="goHome(session.path)">{{ t('openThere', { folder: nameOf(session.home.folder) }) }}</Button>
        <Button @click="saveHome">{{ t('saveThere', { folder: nameOf(session.home.folder) }) }}</Button>
      </Banner>
      <Banner v-else-if="session.conflict" class="message" tone="warning" :text="t('conflict')">
        <Button @click="session.load()">{{ t('takeTheirs') }}</Button>
        <Button @click="session.keep()">{{ t('keepMine') }}</Button>
      </Banner>
      <Banner v-else-if="session.gone" class="message" tone="warning" :text="t('deleted')">
        <Button @click="drop">{{ t('closeIt') }}</Button>
        <Button @click="session.keep()">{{ t('saveAgain') }}</Button>
      </Banner>
      <Banner v-else-if="session.problem" class="message" tone="danger" :text="t('notSaved', { path: session.path, why: fromEngine(session.problem) })">
        <Button @click="session.load()">{{ t('throwAway') }}</Button>
        <Button @click="session.save()">{{ t('tryAgain') }}</Button>
      </Banner>

      <div class="tools" role="toolbar" :aria-label="t('tools')">
        <Button
          v-for="tool in TOOLS" :key="tool" kind="quiet" :icon="ICONS[tool]" :label="t(tool)" :disabled="session.past"
          :aria-pressed="state.activeTool === tool" @click="editor.setTool(tool)"
        />
        <template v-if="!tight">
          <hr />
          <Button kind="quiet" :icon="Undo2" :label="t('undo')" :title="`${t('undo')} (Ctrl+Z)`" :disabled="session.past" @click="step('undoAction')" />
          <Button kind="quiet" :icon="Redo2" :label="t('redo')" :title="`${t('redo')} (Ctrl+Y)`" :disabled="session.past" @click="step('redoAction')" />
        </template>
        <span class="space" />
        <Menu v-if="!tight" :label="t('zoom')" :items="zoomItems">
          <template #button="{ props: button }"><Button v-bind="button" kind="quiet" class="numbers" :title="t('zoom')">{{ Math.round(state.zoom * 100) }}%</Button></template>
        </Menu>
        <Button kind="quiet" :icon="LayersIcon" :label="t('layers')" :aria-pressed="isOpen('layers')" @click="toggle('layers')" />
        <Button kind="quiet" :icon="SlidersHorizontal" :label="t('details')" :aria-pressed="isOpen('details')" @click="toggle('details')" />
      </div>

      <div class="work">
        <Layers v-if="isOpen('layers')" class="list first" :session="session" :inert="session.past" />
        <div ref="paper" class="paper">
          <Banner v-if="failed" class="message" tone="danger" :text="t('noPictures', { why: failed })" />
          <CanvasRoot :show-rulers="false" @ready="ready" @failed="(error) => (failed = error?.message ?? String(error))">
            <CanvasSurface class="surface" data-keyboard tabindex="0" :class="pointed ? 'quiet' : 'fills'" :aria-label="t('surface')" :inert="session.past || null"
              @pointerdown="pointed = true, comments?.down($event)" @pointermove="comments?.move($event)" @pointerup="comments?.up($event)" @blur="pointed = false" />
          </CanvasRoot>
          <p v-if="state.sceneVersion >= 0 && !editor.graph.getNode(state.currentPageId)?.childIds.length" class="hint muted">{{ t('noLayers') }}</p>
          <Comments v-if="commenting && isReady" ref="comments" :session="session" :at="at" :surface="surface" />
          <div v-else-if="selected.length && !session.past && !state.editingTextId" class="chosen">
            <span class="clip">{{ what }}</span>
            <Button v-if="selected.length === 1" size="small" :icon="MessageCirclePlus" @click="writeOn(selected[0])">{{ t('comment') }}</Button>
            <Button
              size="small" :icon="MessageCirclePlus" draggable="true" :title="t('toChatHint')"
              @click="toChat" @dragstart="startDrag($event, layerPiece(session, selected))"
            >{{ t('toChat') }}</Button>
            <Menu size="small" :label="t('more')" :icon="Ellipsis" :items="layerItems" />
          </div>
          <Before v-if="session.past" :key="session.before.order" class="past" :session="session" />
          <Banner v-if="session.past" class="message below" :text="t('beforeText')">
            <Button v-if="canTakeBack" @click="takeBack">{{ t('takeBack') }}</Button>
          </Banner>
        </div>
        <Details v-if="isOpen('details')" class="list last" :session="session" :inert="session.past" />
      </div>
    </div>
  </Pane>
</template>

<style scoped>
.board {
  display: flex;
  flex-direction: column;
  height: 100%;
  container-type: inline-size;
}

.message {
  margin: var(--space-8);
}

.versions {
  display: flex;
  gap: var(--space-4);
}

.comment[aria-pressed='true'],
.versions [aria-pressed='true'] {
  background: var(--tint-picked);
}

/* The ground alone is too weak a sign in the dark, and there is no word that could be bold. */
.comment[aria-pressed='true'] {
  --line: var(--color-accent);
}

.versions [aria-pressed='true'] {
  font-weight: var(--weight-semibold);
}

.tools {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-4) var(--space-8);
  overflow-x: auto;
}

.tools hr {
  flex: none;
  width: 1px;
  height: 20px;
  margin: 0 var(--space-4);
  border: 0;
  background: var(--color-border);
}

.tools [aria-pressed='true'] {
  --line: var(--color-accent);
  background: var(--color-selected);
}

.space {
  flex: 1;
}

.work {
  position: relative;
  display: flex;
  flex: 1;
  min-height: 0;
}

.list {
  flex: none;
  overflow: auto;
  background: var(--color-canvas);
}

.list[inert] > * {
  opacity: 0.5;
}

.first {
  width: 208px;
}

.last {
  width: 240px;
}

.paper {
  flex: 1;
  min-width: 0;
  margin: 0 var(--space-16) var(--space-16);
}

.first + .paper {
  margin-inline-start: 0;
}

.paper:has(+ .last) {
  margin-inline-end: 0;
}

.surface {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}

.surface.quiet {
  outline: none;
}

.hint {
  position: absolute;
  inset: auto var(--space-16) 50%;
  text-align: center;
  pointer-events: none;
}

.chosen {
  position: absolute;
  inset-block-end: var(--space-12);
  inset-inline: var(--space-8);
  display: flex;
  align-items: center;
  gap: var(--space-8);
  width: fit-content;
  max-width: calc(100% - var(--space-16));
  margin-inline: auto;
  padding: var(--space-4) var(--space-4) var(--space-4) var(--space-12);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
}

.past {
  position: absolute;
  inset: 0;
}

.below {
  position: absolute;
  inset: auto 0 0;
}

/* The canvas keeps its size, or nothing of it would be left. */
@container (max-width: 640px) {
  .tools {
    gap: 0;
  }
}

@container (width < 840px) {
  .work > .paper {
    margin-inline: var(--space-16);
  }

  /* It lies on the sheet then, with the same edge. */
  .list {
    position: absolute;
    inset-block: 0 var(--space-16);
    z-index: 1;
    border: var(--border-thin) solid var(--color-border);
    border-radius: var(--radius-12);
    /* Its end can be scrolled out from under the bar of the chosen layer. */
    padding-block-end: var(--space-64);
  }

  .chosen {
    z-index: 2;
  }

  .first {
    inset-inline-start: var(--space-16);
  }

  .last {
    inset-inline-end: var(--space-16);
  }
}
</style>

<style>
/* Their editor types through this field and expects the page to hide it. */
[data-canvas-text-input] {
  position: fixed;
  inset: 0 auto auto 0;
  width: 1px;
  height: 1px;
  opacity: 0;
}
</style>
