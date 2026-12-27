<script setup>
// The box for what the person has pressed in a page, or for the comment whose pin they have pressed. The page itself draws
// the frames and the pins, see pins.js.
import { CircleCheck, CornerLeftUp, CornerRightDown, GripVertical, MessageSquare } from '../ui/icons.js'
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import { open } from '../layout/layout.js'
import { addPiece, startDrag } from '../pieces.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { add, give, isLeft, remove, reply } from './board.js'
import Box from './Box.vue'
import { chatFor, progressOf, sendBox, waitingIn } from './sent.js'
import { t } from './words.js'

const props = defineProps({
  /** As in board.js. */
  board: { type: Object, required: true },
  /** The elements, each with its `box` in the page, and the place in the last one from 0 to 1 where it was pressed. */
  picked: { type: Array, default: () => [] },
  at: { type: Object, default: () => ({ x: 1, y: 0 }) },
  /** How many did not fit. */
  left: { type: Number, default: 0 },
  /** The comment that is open: {id, at, box, gone}, and the `mark` of its element if the page is made from a file. */
  pin: { type: Object, default: null },
  /** From a box in the page to one in the room that this one has. */
  place: { type: Function, required: true },
  room: { type: Object, required: true },
  own: { type: String, default: '' },
  folder: { type: String, default: '' },
  /** Makes the piece for a message: make(picked, note). */
  make: { type: Function, required: true },
  /** Ends when all is known about what was picked. */
  known: { type: Promise, default: null },
  /** Nobody has pressed anything: the page came anew and has found these again. The keyboard stays where it is. */
  found: Boolean,
})
/** "step" goes "up", "down", "left" or "right" from the last element. "posted" has the id of the new comment. "waits" says that the elements went into a message without one. */
const emit = defineEmits(['step', 'close', 'posted', 'waits'])

const thread = computed(() => props.pin && props.board.threads.find(({ id }) => id === props.pin.id))
const elements = computed(() => thread.value?.picked ?? props.picked)
const isOpen = computed(() => elements.value.length > 0)
const target = computed(() => props.place(thread.value ? props.pin.box : props.picked.at(-1).box))
const spot = computed(() => {
  const { x, y } = thread.value ? props.pin.at : props.at
  return { x: target.value.x + target.value.width * x, y: target.value.y + target.value.height * y }
})
const text = computed({
  get: () => (thread.value ? (props.board.answers[thread.value.id] ?? '') : props.board.note),
  set: (value) => (thread.value ? (props.board.answers[thread.value.id] = value) : (props.board.note = value)),
})
const piece = computed(() => props.make(elements.value, ''))
const name = computed(() => (thread.value ? `${thread.value.n}. ${thread.value.name}` : elements.value.length > 1 ? t('several', { n: elements.value.length }) : piece.value.title))
const progress = computed(() => thread.value && progressOf(thread.value.id))
const chat = computed(() => chatFor(props.own, props.folder) ?? '')

const busy = ref(false)
/** `change` puts something into the message box. */
async function toBox(change, now) {
  const [{ board, folder, known }, to] = [props, chat.value]
  busy.value = true
  await attempt(async () => {
    await known
    await change({ chat: to, folder })
    if (now) board.told = await sendBox(to, folder)
  })
  busy.value = false
}
function post(words, now) {
  const { board, make, picked, at } = props
  let one = thread.value
  text.value = ''
  if (one && words) reply(one, words)
  else if (!one && words) {
    one = add(board, { name: piece.value.title, picked, at }, words)
    emit('posted', one.id)
  } else if (!one && now) return toBox(() => {}, true)
  else if (!one) {
    // Without words, there is nothing to put a pin on. The person writes about it in the message.
    emit('waits')
    return toBox(({ chat }) => addPiece(chat || 'new', make(picked, '')))
  }
  return toBox((to) => (words ? give(board, one, make, to) : null), now)
}

const waiting = () => props.make(props.picked, props.board.note.trim())
/** It was dragged into a message. */
function waits() {
  props.board.note = ''
  emit('waits')
}
function settle() {
  remove(props.board, thread.value.id)
  emit('close')
}

/** With nothing written, the arrow keys have nothing else to do. */
function keys(event) {
  const [, way] = /^Arrow(Up|Down|Left|Right)$/.exec(event.key) ?? []
  if (thread.value || text.value || !way || !event.target.closest('.write')) return
  event.preventDefault()
  emit('step', way.toLowerCase())
}
const box = useTemplateRef('box')
watch(() => [props.picked, props.at, thread.value], () => isOpen.value && !props.found && nextTick(() => box.value?.focus()), { immediate: true })

/** The file has changed since the comment was made, so its tags have other numbers now. Of the last one, the page knows it. */
watch(() => [props.pin?.id, props.pin?.mark], ([, mark]) => {
  const all = thread.value?.picked
  if (mark !== undefined && all && all.at(-1).mark !== mark) all.forEach((one, n) => (one.mark = n === all.length - 1 ? mark : -1))
}, { immediate: true })
</script>

<template>
  <Box
    v-if="isOpen" ref="box" :key="thread?.id ?? ''" v-model:text="text" :name="name" :where="piece.from" :spot="spot" :target="target" :room="room"
    :entries="thread?.entries" :progress="progress" :is-left="Boolean(thread && isLeft(thread))" :busy="busy" :chat="chat" :others="waitingIn(chat, thread?.id)" :along="() => piece.text" @keydown.capture="keys" @close="emit('close')" @post="post" @collect="toBox((to) => give(board, thread, make, to))"
  >
    <template v-if="!thread" #name>
      <span class="handle" draggable="true" :title="t('drag')" @dragstart="startDrag($event, waiting())" @dragend="$event.dataTransfer.dropEffect !== 'none' && waits()" @mousedown.stop><GripVertical :size="16" aria-hidden="true" /><b class="clip">{{ name }}</b></span>
    </template>
    <template #buttons>
      <template v-if="thread">
        <Button v-if="progress?.chat" size="small" kind="quiet" :icon="MessageSquare" :label="t('showChat')" @click="open({ pane: 'chat', chat: progress.chat }, { where: 'side' })" />
        <Button size="small" kind="quiet" :icon="CircleCheck" :label="t('resolve')" @click="settle" />
      </template>
      <template v-else>
        <Button size="small" kind="quiet" :icon="CornerLeftUp" :label="t('outer')" :disabled="picked.at(-1).outer === false" @click="emit('step', 'up')" />
        <Button size="small" kind="quiet" :icon="CornerRightDown" :label="t('inner')" :disabled="picked.at(-1).inner === false" @click="emit('step', 'down')" />
      </template>
    </template>
    <p v-if="thread && pin.gone" class="caption muted">{{ t('elementGone') }}</p>
    <p v-if="left && !thread" class="caption" role="status">{{ t('left', { n: picked.length, left }) }}</p>
    <template v-if="!thread" #more><slot /></template>
  </Box>
</template>

<style scoped>
/* Dragging the name brings it into a message. Beside it, there is always room to move the box itself. */
.handle {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-width: 0;
  max-width: 60%;
  margin-inline-end: auto;
  cursor: grab;
}

.handle > svg {
  flex: none;
  color: var(--color-text-muted);
}
</style>
