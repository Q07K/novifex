<script setup>
// The comments above the drawing: a press on a layer opens a box for one, and a numbered pin stays there. They show only
// while the comment tool is on, and their names, places and answers come from threads.js and comments.js.
import { commentThreadNumbers } from '@open-pencil/scene-graph/comments'
import { ArrowUp, CircleCheck, CornerLeftUp, Ellipsis, LoaderCircle, MessageSquare, RotateCcw, Trash2 } from '../ui/icons.js'
import { computed, nextTick, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import Box from '../comments/Box.vue'
import { unanswered } from '../comments/rules.js'
import { progressOf, sendBox, waitingIn } from '../comments/sent.js'
import { t as shared } from '../comments/words.js'
import { open as show } from '../layout/layout.js'
import { addPiece } from '../pieces.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import Menu from '../ui/Menu.vue'
import { add, chatFor, collect, remove, reply, resolve } from './comments.js'
import { layerPiece } from './piece.js'
import { COMMENT } from './session.js'
import { boxOf, commentPiece, layerAt, layerIn, layersOf, pinOf, said } from './threads.js'
import { t } from './words.js'

const props = defineProps({ session: { type: Object, required: true }, at: { type: Object, required: true }, surface: { type: Object, default: null } })
const { session } = props
const { editor } = session
const { state } = editor

/** Goes up after the drawing has followed a change of the view, so that the pins do not run ahead of it. */
const drawn = ref(0)
let frame = 0
watch(() => [state.panX, state.panY, state.zoom, state.renderVersion, state.sceneVersion, state.currentPageId, state.rotationPreview, session.size], () => {
  cancelAnimationFrame(frame)
  frame = requestAnimationFrame(() => drawn.value++)
})
onUnmounted(() => cancelAnimationFrame(frame))

const numbers = computed(() => commentThreadNumbers(session.threads))
const pins = computed(() => {
  drawn.value
  return session.threads
    .filter((thread) => !thread.deleted && thread.pageId === state.currentPageId && (!thread.resolved || thread.id === session.comment?.thread))
    .map((thread) => ({ thread, n: numbers.value.get(thread.id), lost: !layersOf(editor.graph, thread).length, progress: progressOf(thread.id), ...pinOf(editor, thread) }))
})

// The box that is open. What is written in it stays until it is sent, see session.js.
const thread = computed(() => session.threads.find(({ id, deleted }) => id === session.comment?.thread && !deleted))
const layer = computed(() => {
  state.sceneVersion
  const { node } = session.comment ?? {}
  return node ? editor.graph.getNode(node) : null
})
/** All that were pressed with Shift, too. A chat may delete some meanwhile. */
const layers = computed(() => {
  state.sceneVersion
  return (session.comment?.nodes ?? []).filter((id) => editor.graph.getNode(id))
})
/** It waits while the person looks at another page. */
const isOpen = computed(() => (thread.value?.pageId ?? session.comment?.page) === state.currentPageId)
const key = computed(() => session.comment?.thread ?? session.comment?.key ?? session.comment?.node)
const text = computed({ get: () => session.notes[key.value] ?? '', set: (value) => (session.notes[key.value] = value) })
const outer = computed(() => {
  const parent = layer.value && editor.graph.getNode(layer.value.parentId)
  return parent && parent.type !== 'CANVAS' ? parent : null
})
/** The words go along to another layer, because it is another try of the same comment. */
function carry(from, to) {
  if (from === to || session.notes[to]?.trim()) return
  session.notes[to] = session.notes[from]
  delete session.notes[from]
}
function goOut() {
  const { node, nodes, key } = session.comment
  const { id, name } = outer.value
  if (!key) carry(node, id)
  session.comment = { ...session.comment, node: id, nodes: [...new Set(nodes.map((one) => (one === node ? id : one)))], name }
}
function close() {
  session.comment = null
  props.surface?.focus({ preventScroll: true })
}

const busy = ref(false)
const told = ref('')
const chat = computed(() => chatFor(session, props.at.chat) ?? '')
const waiting = computed(() => waitingIn(chat.value))
/** `change` puts something into the message box. */
async function toBox(change, now) {
  const to = chat.value
  busy.value = true
  await attempt(async () => {
    await change(to)
    if (now) told.value = await sendBox(to, session.folder)
  })
  busy.value = false
}
const send = () => toBox(() => {}, true)
function post(words, now) {
  const { node, at, thread: id } = session.comment
  if (!words && now) return send()
  delete session.notes[key.value]
  if (id) {
    reply(session, id, words)
    return toBox((to) => collect(session, to, [id]), now)
  }
  const ids = layers.value
  // The pin stays, and the next layer can be pressed at once.
  close()
  // Without words, there is nothing to put a pin on. The person writes about it in the message.
  if (!words) return toBox((to) => addPiece(to || 'new', layerPiece(session, ids)))
  const made = add(session, editor.graph.getNode(node), ids, at, words)
  return toBox((to) => collect(session, to, [made]), now)
}
const along = () => (thread.value ? commentPiece(session, thread.value) : layers.value.length ? layerPiece(session, layers.value) : { text: '' }).text
const isLeft = computed(() => thread.value && !progressOf(thread.value.id) && unanswered(said(thread.value)).length > 0)
const progress = computed(() => thread.value && progressOf(thread.value.id))
const threadItems = computed(() => [
  ...(progress.value?.chat ? [{ label: shared('showChat'), icon: MessageSquare, run: () => show({ pane: 'chat', chat: progress.value.chat }, { where: 'side' }) }] : []),
  { label: shared('removeComment'), icon: Trash2, danger: true, run: () => { remove(session, thread.value.id); close() } },
])
function settle() {
  const { id, resolved } = thread.value
  resolve(session, id, !resolved)
  if (!resolved) close()
}

// Pointing at layers. The drawing calls these.
const hovered = computed(() => {
  drawn.value
  const node = state.hoveredNodeId && editor.graph.getNode(state.hoveredNodeId)
  return node ? { name: node.name, ...boxOf(editor, node.id) } : null
})
const placeOf = (event) => {
  const { left, top } = props.surface.getBoundingClientRect()
  return { x: event.clientX - left, y: event.clientY - top }
}
let from = null
function down(event) {
  from = event.button === 0 && state.activeTool === COMMENT ? placeOf(event) : null
}
function move(event) {
  if (!event.buttons) editor.setHoveredNode(layerAt(editor, placeOf(event))?.id ?? null)
}
function up(event) {
  const place = placeOf(event)
  const isPress = from && Math.hypot(place.x - from.x, place.y - from.y) < 5
  from = null
  // The drawing takes the keyboard with every press, and there its letters are commands.
  if (!isPress) return takeKeyboard()
  const node = layerAt(editor, place)
  const at = editor.screenToCanvas(place.x, place.y)
  if (node && event.shiftKey && isOpen.value && layers.value.length) join(node, at)
  else if (node) write(node, at)
  else session.comment = null
}
/** One comment for several layers: a press with Shift adds a layer, or takes it out again. */
function join(node, at) {
  const { comment } = session
  const isIn = layers.value.includes(node.id)
  const nodes = isIn ? layers.value.filter((id) => id !== node.id) : [...layers.value, node.id]
  if (!nodes.length) return void (session.comment = null)
  const last = editor.graph.getNode(isIn && nodes.includes(comment.node) ? comment.node : nodes.at(-1))
  session.comment = { ...comment, key: comment.key ?? comment.node, node: last.id, nodes, name: last.name, at: isIn ? comment.at : at }
}
/** Without a place, the comment is at the upper right corner of the layer. */
function write(node, at) {
  session.settle()
  if (!at) {
    const { x, y, width } = boxOf(editor, node.id)
    at = editor.screenToCanvas(x + width, y)
  }
  // What was being written on a layer that a chat has deleted meanwhile.
  const lost = Object.keys(session.notes).find((id) => session.notes[id]?.trim() && !editor.graph.getNode(id) && !session.threads.some((one) => one.id === id))
  if (lost && !session.notes[node.id]?.trim()) {
    session.notes[node.id] = session.notes[lost]
    delete session.notes[lost]
  }
  session.comment = { node: node.id, nodes: [node.id], name: node.name, page: editor.graph.pageOf(node.id), at }
}
const field = useTemplateRef('field')
const takeKeyboard = () => nextTick(() => field.value?.focus())
watch(() => [session.comment, isOpen.value], takeKeyboard, { immediate: true })
defineExpose({ down, move, up, write })

// The box stands next to what it is about and inside the drawing.
const spot = computed(() => {
  drawn.value
  if (!isOpen.value) return null
  if (thread.value) return pinOf(editor, thread.value)
  const { x, y } = session.comment.at
  return { x: x * state.zoom + state.panX, y: y * state.zoom + state.panY }
})
/** The layer that the box stands next to. */
const main = computed(() => {
  state.sceneVersion
  return thread.value ? (layerIn(editor.graph, thread.value) ?? layersOf(editor.graph, thread.value)[0])?.id : layer.value?.id
})
const target = computed(() => {
  drawn.value
  return main.value ? boxOf(editor, main.value) : null
})
/** The other layers of the comment. */
const besides = computed(() => {
  drawn.value
  const all = thread.value ? layersOf(editor.graph, thread.value).map(({ id }) => id) : layers.value
  return isOpen.value ? all.filter((id) => id !== main.value).map((id) => boxOf(editor, id)) : []
})
const name = computed(() => {
  if (thread.value) {
    const names = thread.value.layers ? layersOf(editor.graph, thread.value).map(({ name }) => name).join(', ') : ''
    return `${numbers.value.get(thread.value.id)}. ${names || (thread.value.nodeName ?? '')}`
  }
  return layers.value.length > 1 ? shared('several', { n: layers.value.length }) : session.comment.name
})
const inPixels = ({ x, y, width, height: high }) => ({ left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${high}px` })

// A press on a pin can come with a wheel that means the drawing.
const pass = (event) => props.surface?.dispatchEvent(new WheelEvent(event.type, event))
</script>

<template>
  <div class="comments">
    <span v-if="hovered && !isOpen" class="name caption clip" :style="{ left: `${Math.max(0, hovered.x)}px`, top: `${Math.max(0, hovered.y - 24)}px` }">{{ hovered.name }}</span>
    <div v-for="(box, n) in target ? [target, ...besides] : besides" :key="n" class="target" :style="inPixels(box)" />
    <button
      v-for="pin in pins" :key="pin.thread.id" type="button" class="pin" :class="{ lost: pin.lost, resolved: pin.thread.resolved }" :style="{ left: `${pin.x}px`, top: `${pin.y}px` }"
      :aria-label="t('commentOn', { n: pin.n, layer: pin.thread.nodeName ?? '' })" :title="pin.thread.text" :aria-pressed="session.comment?.thread === pin.thread.id"
      @click="session.comment = { thread: pin.thread.id }" @wheel.prevent="pass"
    >
      <LoaderCircle v-if="pin.progress?.state === 'works'" class="turning" :size="16" aria-hidden="true" />
      <template v-else>{{ pin.n }}</template>
    </button>

    <Box
      v-if="isOpen" ref="field" :key="thread?.id ?? ''" v-model:text="text" :name="name" :spot="spot" :target="target" :room="session.size"
      :entries="thread ? said(thread) : []" :progress="progress" :is-left="Boolean(isLeft)" :busy="busy" :chat="chat" :others="waitingIn(chat, thread?.id)" :blocked="!thread && !layer" :along="along" @close="close" @post="post" @collect="toBox((to) => collect(session, to, [thread.id]))"
    >
      <template #buttons>
        <Button v-if="outer" size="small" kind="quiet" :icon="CornerLeftUp" :label="t('outerLayer', { name: outer.name })" @click="goOut" />
        <template v-if="thread">
          <Button size="small" kind="quiet" :icon="thread.resolved ? RotateCcw : CircleCheck" :label="thread.resolved ? t('reopen') : shared('resolve')" @click="settle" />
          <Menu size="small" :label="t('more')" :icon="Ellipsis" :items="threadItems" />
        </template>
      </template>
      <p v-if="thread && !main" class="caption muted">{{ t('layerGone') }}</p>
      <p v-else-if="!thread && !layer" class="caption" role="status">{{ t('layerWentAway') }}</p>
    </Box>
    <div v-else class="tip caption">
      <p role="status">{{ waiting ? shared('collected', { n: waiting }) : told || t('commentTip') }}</p>
      <Button v-if="waiting" size="small" kind="primary" :icon="ArrowUp" :title="shared('sendAllAbout')" :busy="busy" @click="send">{{ shared('sendAll', { n: waiting }) }}</Button>
    </div>
  </div>
</template>

<style scoped>
.comments {
  position: absolute;
  inset: 0;
  /* Not hidden: a pin that gets the keyboard would scroll it away from the drawing. */
  overflow: clip;
  pointer-events: none;
}

.name {
  position: absolute;
  max-width: 200px;
  padding: 0 var(--space-4);
  border-radius: var(--radius-4);
  background: var(--color-accent);
  color: var(--color-on-accent);
}

.target {
  position: absolute;
  border: 2px solid var(--color-accent);
}

.pin {
  position: absolute;
  display: grid;
  place-items: center;
  min-width: 28px;
  height: 28px;
  padding: 0 var(--space-4);
  border: 2px solid var(--color-raised);
  border-radius: 14px 14px 14px 0;
  background: var(--color-accent);
  color: var(--color-on-accent);
  font: var(--text-caption);
  font-weight: var(--weight-semibold);
  box-shadow: var(--shadow-overlay);
  /* Its lower left corner points at the place. */
  transform: translateY(-100%);
  pointer-events: auto;
}

.pin[aria-pressed='true'] {
  outline: 2px solid var(--color-accent);
}

.pin.lost,
.pin.resolved {
  background: var(--color-raised);
  color: var(--color-text-muted);
  border: 0;
  padding-inline: var(--space-6);
}

.pin.lost:not([aria-pressed='true']),
.pin.resolved:not([aria-pressed='true']) {
  outline: var(--border-thin) dashed var(--color-border-control);
  outline-offset: calc(-1 * var(--border-thin));
}

.turning {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    transform: rotate(1turn);
  }
}

.tip {
  position: absolute;
  display: flex;
  align-items: center;
  gap: var(--space-12);
  inset-block-end: var(--space-12);
  inset-inline: var(--space-8);
  width: fit-content;
  max-width: calc(100% - var(--space-16));
  margin-inline: auto;
  padding: var(--space-4) var(--space-12);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
  pointer-events: auto;
}
</style>
