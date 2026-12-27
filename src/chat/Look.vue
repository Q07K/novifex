<script setup>
// A picture as large as the window allows, or as large as somebody wants it. Without a `picture`, the default slot fills
// the space. The slot "tools" has buttons for what is shown.
import { X, ZoomIn, ZoomOut } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useTemplateRef } from 'vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { t } from './texts.js'

const props = defineProps({
  name: { type: String, required: true },
  /** {url, width, height, text}, with a `text` if it is an SVG */
  picture: { type: Object, default: null },
})
const emit = defineEmits(['close'])

const STEP = 1.25
/** Pixels of the longer side. More only takes memory. */
const MOST = 16_000

const room = useTemplateRef('room')
const space = ref({ width: 0, height: 0 })
/** 0 is as large as fits. */
const zoom = ref(0)
/** An SVG stays sharp, so it may become larger to fill the space. */
const fitting = computed(() => {
  const { width, height, text } = props.picture
  return Math.min(space.value.width / width, space.value.height / height, text ? Infinity : 1)
})
const scale = computed(() => zoom.value || fitting.value)

const observer = new ResizeObserver(([entry]) => (space.value = { width: entry.contentRect.width, height: entry.contentRect.height }))
onMounted(() => observer.observe(room.value))
onBeforeUnmount(() => observer.disconnect())

/** `at` is the place in the room that stays where it is: the mouse, or the middle. */
async function zoomTo(value, at = { x: space.value.width / 2, y: space.value.height / 2 }) {
  const { width, height } = props.picture
  const old = scale.value
  const { scrollLeft, scrollTop } = room.value
  zoom.value = value && Math.min(MOST / Math.max(width, height), Math.max(0.05, value))
  await nextTick()
  const part = scale.value / old
  room.value?.scrollTo((scrollLeft + at.x) * part - at.x, (scrollTop + at.y) * part - at.y)
}

function wheel(event) {
  if (!props.picture || !event.ctrlKey) return
  event.preventDefault()
  const { x, y } = room.value.getBoundingClientRect()
  zoomTo(scale.value * (event.deltaY < 0 ? STEP : 1 / STEP), { x: event.clientX - x, y: event.clientY - y })
}

function key(event) {
  const act = { '+': () => zoomTo(scale.value * STEP), '=': () => zoomTo(scale.value * STEP), '-': () => zoomTo(scale.value / STEP), 0: () => zoomTo(0), 1: () => zoomTo(1) }[event.key]
  if (!act || !props.picture || event.altKey || event.metaKey) return
  event.preventDefault()
  act()
}

// Dragging moves what is larger than the space.
let from = null
function down(event) {
  if (event.button || !props.picture) return
  from = { x: event.clientX + room.value.scrollLeft, y: event.clientY + room.value.scrollTop }
  room.value.setPointerCapture(event.pointerId)
}
const move = ({ clientX, clientY }) => from && room.value.scrollTo(from.x - clientX, from.y - clientY)
</script>

<template>
  <!-- What is inside a message hides its buttons, and is not drawn while it is far away. That is not meant for this. -->
  <Teleport to="body">
    <Dialog class="look" wide :title="name" @close="emit('close')" @keydown="key">
      <div ref="room" class="room" :class="{ ground: picture }" tabindex="0" autofocus :aria-label="name" @wheel="wheel" @pointerdown="down" @pointermove="move" @pointerup="from = null" @pointercancel="from = null" @dblclick="picture && zoomTo(zoom ? 0 : 1)">
        <img v-if="picture" :src="picture.url" :alt="name" draggable="false" :style="{ width: `${picture.width * scale}px`, height: `${picture.height * scale}px` }" />
        <slot v-else />
      </div>
      <template #actions>
        <div v-if="picture" class="zoom">
          <Button kind="quiet" :icon="ZoomOut" :label="t('zoomOut')" @click="zoomTo(scale / STEP)" />
          <span class="numbers" role="status">{{ Math.round(scale * 100) }}%</span>
          <Button kind="quiet" :icon="ZoomIn" :label="t('zoomIn')" @click="zoomTo(scale * STEP)" />
          <Button kind="quiet" :aria-pressed="!zoom" @click="zoomTo(0)">{{ t('zoomFit') }}</Button>
          <Button kind="quiet" :aria-pressed="zoom === 1" @click="zoomTo(1)">100%</Button>
          <span class="caption muted numbers">{{ Math.round(picture.width) }} × {{ Math.round(picture.height) }}</span>
        </div>
        <slot name="tools" />
        <Button :icon="X" @click="emit('close')">{{ t('close') }}</Button>
      </template>
    </Dialog>
  </Teleport>
</template>

<style scoped>
dialog.look {
  width: calc(100vw - var(--space-32));
}

.room {
  height: calc(100vh - 224px);
  min-height: 120px;
  overflow: auto;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
  display: grid;
}

/* The buttons need a second line there. */
@media (max-width: 640px) {
  .room {
    height: calc(100vh - 272px);
  }
}

.ground:active {
  cursor: grabbing;
}

/* Most pictures without a ground of their own are made for a light page. */
.ground {
  background: var(--color-canvas);
  color-scheme: light;
  cursor: grab;
}

img {
  display: block;
  max-width: none;
  margin: auto;
}

.zoom {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4);
  margin-inline-end: auto;
}

.zoom > [role='status'] {
  min-width: var(--space-48);
  text-align: center;
}

.zoom > [aria-pressed='true'] {
  --line: var(--color-accent);
  background: var(--color-selected);
}
</style>
