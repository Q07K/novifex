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
  /** The slot has only a few words. */
  short: Boolean,
})
const emit = defineEmits(['close'])

const STEP = 1.25
/** Pixels of the longer side. More only takes memory. */
const MOST = 16_000

/** What stays free beside the window. Above, the buttons of the app are there. */
const AROUND = 40
/** The row with the name */
const HEAD = 48
/** A small picture still needs the space for its name and the buttons. */
const LEAST = { width: 560, height: 240 }

const room = useTemplateRef('room')
/** The space that there is at most */
const most = ref({ width: 0, height: 0 })
const measure = () => (most.value = { width: innerWidth - 2 * AROUND, height: innerHeight - 2 * AROUND - HEAD })
measure()
onMounted(() => addEventListener('resize', measure))
onBeforeUnmount(() => removeEventListener('resize', measure))

/** 0 is as large as fits. */
const zoom = ref(0)
/** An SVG stays sharp, so it may become larger to fill the space. */
const fitting = computed(() => {
  const { width, height, text } = props.picture
  return Math.min(most.value.width / width, most.value.height / height, text ? Infinity : 1)
})
const scale = computed(() => zoom.value || fitting.value)

const within = (width, height) => ({ width: Math.min(most.value.width, Math.max(LEAST.width, width)), height: Math.min(most.value.height, Math.max(LEAST.height, height)) })
/** As large as the picture. Once it is larger than that, all there is: so the buttons move once and not with every click. */
const space = computed(() => {
  if (!props.picture) return props.short ? within(0, 0) : most.value
  const { width, height } = props.picture
  const small = within(width * fitting.value, height * fitting.value)
  return isOver(small) ? most.value : small
})
const isOver = (space) => props.picture.width * scale.value > space.width + 1 || props.picture.height * scale.value > space.height + 1
const canMove = computed(() => Boolean(props.picture) && isOver(space.value))

/** What is at `at`, a place on the screen, stays there. Without one, it is the middle of the picture that shows. */
async function zoomTo(value, at) {
  const { width, height } = props.picture
  const middle = () => {
    const { left, top } = room.value.getBoundingClientRect()
    return { x: left + room.value.clientWidth / 2, y: top + room.value.clientHeight / 2 }
  }
  const box = () => room.value.firstElementChild.getBoundingClientRect()
  const [old, from] = [box(), at ?? middle()]
  zoom.value = value && Math.min(MOST / Math.max(width, height), Math.max(0.05, value))
  await nextTick()
  if (!room.value) return
  const [now, to] = [box(), at ?? middle()]
  room.value.scrollBy(now.left + ((from.x - old.left) / old.width) * now.width - to.x, now.top + ((from.y - old.top) / old.height) * now.height - to.y)
}
/** Between all of it and its own size */
const turn = () => zoomTo(scale.value === fitting.value ? 1 : 0)

function wheel(event) {
  if (!props.picture || !event.ctrlKey) return
  event.preventDefault()
  zoomTo(scale.value * (event.deltaY < 0 ? STEP : 1 / STEP), { x: event.clientX, y: event.clientY })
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
    <Dialog class="look" :title="name" @close="emit('close')" @keydown="key">
      <template #whole="{ id }">
        <header>
          <div class="title">
            <h1 :id="id" class="clip" :title="name">{{ name }}</h1>
            <span v-if="picture" class="caption muted numbers">{{ Math.round(picture.width) }} × {{ Math.round(picture.height) }}</span>
          </div>
          <div v-if="picture" class="buttons">
            <Button kind="quiet" :icon="ZoomOut" :label="t('zoomOut')" @click="zoomTo(scale / STEP)" />
            <Button kind="quiet" class="numbers percent" aria-live="polite" :title="scale === fitting ? '100%' : t('zoomFit')" @click="turn">{{ Math.round(scale * 100) }}%</Button>
            <Button kind="quiet" :icon="ZoomIn" :label="t('zoomIn')" @click="zoomTo(scale * STEP)" />
          </div>
          <div class="buttons">
            <slot name="tools" />
            <Button kind="quiet" :icon="X" :label="t('close')" @click="emit('close')" />
          </div>
        </header>
        <div ref="room" class="room" :class="{ whole: picture && !canMove, move: canMove }" :style="{ width: `${space.width}px`, height: `${space.height}px` }" tabindex="0" autofocus :aria-label="name" @wheel="wheel" @pointerdown="down" @pointermove="move" @pointerup="from = null" @pointercancel="from = null" @dblclick="picture && turn()">
          <img v-if="picture" :src="picture.url" :alt="name" draggable="false" :style="{ width: `${picture.width * scale}px`, height: `${picture.height * scale}px` }" />
          <slot v-else />
        </div>
      </template>
    </Dialog>
  </Teleport>
</template>

<style scoped>
dialog.look {
  width: fit-content;
  overflow: hidden;
}

/* Its words do not make the window wider than the picture. */
header {
  contain: inline-size;
  display: flex;
  align-items: center;
  gap: var(--space-8);
  height: var(--space-48);
  padding: 0 var(--space-8) 0 var(--space-16);
}

.title {
  display: flex;
  flex: 1;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

h1 {
  font: var(--text-heading);
}

.title > .caption {
  flex: none;
}

.buttons {
  display: flex;
  flex: none;
}

/* As wide for "9%" as for "1600%", so that its neighbours stay where they are. */
.percent {
  width: var(--space-64);
  padding: 0;
}

.room {
  display: grid;
  overflow: auto;
  background: var(--color-inset);
}

/* Inside, because the window cuts off what is around it. */
.room:focus-visible {
  outline-offset: calc(-1 * var(--border-thick));
}

/* A part of a pixel too much would give it scroll bars. */
.whole {
  overflow: hidden;
}

.move {
  cursor: grab;
}

.move:active {
  cursor: grabbing;
}

/* Most pictures without a ground of their own are made for a light page. */
img {
  display: block;
  max-width: none;
  margin: auto;
  background: var(--color-canvas);
  color-scheme: light;
}

/* The name needs the space more. */
@media (max-width: 480px) {
  .title > .caption {
    display: none;
  }
}
</style>
