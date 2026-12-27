<script setup>
// The box of a comment: what is written so far, a field, and what goes along. It stands next to what the comment is about,
// inside of `room`. What it is about is up to its user.
import { ChevronRight, MessageCirclePlus, X } from '../ui/icons.js'
import { computed, nextTick, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import Markdown from '../chat/Markdown.vue'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import { keepIn, placeNear } from './rules.js'
import { t } from './words.js'
import Write from './Write.vue'

const props = defineProps({
  name: { type: String, required: true },
  /** Where that is in the code, if anybody knows. */
  where: { type: String, default: '' },
  /** Its pin or the pressed place, and its frame: {x, y} and {x, y, width, height}, counted from the corner of `room`. */
  spot: { type: Object, required: true },
  target: { type: Object, default: null },
  room: { type: Object, required: true },
  /** Of a comment that is there already: {id, text, agent, author}, from the first to the last. */
  entries: { type: Array, default: () => [] },
  /** As `progressOf` of sent.js gives it. */
  progress: { type: Object, default: null },
  /** Something in it is neither in a message box nor sent. */
  isLeft: Boolean,
  /** What the field asks for. */
  question: { type: String, default: () => t('whatToChange') },
  /** How much is in the message box already, beside this. */
  others: { type: Number, default: 0 },
  busy: Boolean,
  /** The id of the chat that it goes to, or ''. */
  chat: { type: String, default: '' },
  blocked: Boolean,
  /** Gives the text that goes along with the comment. */
  along: { type: Function, required: true },
})
/** "collect" puts what is left into the message box, and "post" is that of Write.vue. */
const emit = defineEmits(['close', 'post', 'collect'])
const text = defineModel('text', { type: String, default: '' })

const isThere = computed(() => props.entries.length > 0)
const chatName = computed(() => state.cards[props.chat]?.title ?? '')
const hint = computed(() => (state.chats[props.chat]?.mode === 'look' ? t('onlyLooks') : ''))
const isOpen = ref(false)

const width = computed(() => Math.min(300, props.room.width - 16))
const box = useTemplateRef('box')
/** Where the person has put it. It may have covered something that they want to press as well. */
const moved = ref(null)
function move({ button, target, pointerId, clientX, clientY }) {
  if (button || target.closest('button, [draggable]')) return
  const element = box.value
  const [left, top] = [clientX - element.offsetLeft, clientY - element.offsetTop]
  const go = (event) => (moved.value = { x: event.clientX - left, y: event.clientY - top })
  element.setPointerCapture(pointerId)
  element.addEventListener('pointermove', go)
  element.addEventListener('lostpointercapture', () => element.removeEventListener('pointermove', go), { once: true })
}
const height = ref(0)
const sizes = new ResizeObserver(([{ target }]) => (height.value = target.offsetHeight))
watch(box, (now) => now && sizes.observe(now), { flush: 'post' })
onUnmounted(() => sizes.disconnect())
const place = computed(() => {
  const size = { width: width.value, height: height.value }
  const { x, y } = moved.value ? keepIn(moved.value, size, props.room) : placeNear(props.spot, props.target ?? { ...props.spot, width: 0, height: 0 }, size, props.room)
  return { left: `${x}px`, top: `${y}px`, width: `${width.value}px` }
})

const list = useTemplateRef('list')
watch(() => props.entries.length, async () => {
  await nextTick()
  if (list.value) list.value.scrollTop = list.value.scrollHeight
}, { immediate: true })

const field = useTemplateRef('field')
defineExpose({ focus: () => field.value?.focus() })
/** Its button goes away, and the keyboard would go with it. */
function collect() {
  field.value?.focus()
  emit('collect')
}
</script>

<template>
  <section ref="box" class="box" role="dialog" tabindex="-1" :aria-label="t(isThere ? 'thread' : 'newComment')" :style="place" @keydown.esc.stop.prevent="emit('close')" @keydown.space.stop>
    <header @mousedown.prevent @pointerdown="move">
      <slot name="name"><b class="clip" :title="name">{{ name }}</b></slot>
      <slot name="buttons" />
      <Button size="small" kind="quiet" :icon="X" :label="t('closeBox')" @click="emit('close')" />
    </header>
    <code v-if="where" class="clip muted" :title="where">{{ where }}</code>
    <slot />
    <template v-if="isThere">
      <ol ref="list" tabindex="0">
        <li v-for="entry in entries" :key="entry.id">
          <span class="caption muted clip">{{ entry.agent || entry.author || t('me') }}</span>
          <Markdown v-if="entry.agent" class="words" :text="entry.text" />
          <p v-else class="words">{{ entry.text }}</p>
        </li>
      </ol>
      <p v-if="progress" class="caption muted" role="status">{{ t(`comment_${progress.state}`) }}</p>
      <Button v-else-if="isLeft" size="small" :icon="MessageCirclePlus" :busy="busy" @click="collect">{{ t('toMessage') }}</Button>
    </template>
    <Write
      ref="field" v-model:text="text" :blocked="blocked" :label="isThere ? t('answer') : question" :chat="chatName" :hint="hint" :others="others" :is-in="progress?.state === 'drafted'" :busy="busy" :plain="!isThere"
      @post="(words, now) => emit('post', words, now)"
    />
    <slot name="more" />
    <details class="fold" @toggle="isOpen = $event.target.open">
      <summary><ChevronRight :size="16" aria-hidden="true" />{{ t('along') }}</summary>
      <pre v-if="isOpen" tabindex="0">{{ along() }}</pre>
    </details>
  </section>
</template>

<style scoped>
.box {
  position: absolute;
  /* Above a list that lies over the drawing. */
  z-index: 2;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  max-height: calc(100% - var(--space-16));
  padding: var(--space-8) var(--space-12) var(--space-12);
  overflow: auto;
  border: 0;
  border-radius: var(--radius-12);
  background: var(--color-raised);
  box-shadow: var(--shadow-overlay);
  pointer-events: auto;
  /* It has the keyboard only after a press beside its fields, so that this does not reach what lies below. Its outline is its line, drawn inside. */
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
}

header {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  cursor: move;
  touch-action: none;
}

header :deep(b) {
  flex: 1;
  font-weight: var(--weight-semibold);
}

code,
pre {
  font-size: 12px;
}

ol {
  display: grid;
  gap: var(--space-12);
  max-height: 240px;
  padding: 0;
  overflow: auto;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
}

.words {
  font: var(--text-ui);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

.box :deep(.fold) > summary {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-small);
  color: var(--color-text-muted);
  font: var(--text-caption);
  list-style: none;
  cursor: pointer;
}

.box :deep(.fold)[open] > summary > svg {
  transform: rotate(90deg);
}

pre {
  max-height: 200px;
  margin: 0;
  padding: var(--space-8);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
