<script setup>
// A page in the frame at the size of a phone, a tablet or a large screen, made smaller if there is no room for it.
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { X } from '../ui/icons.js'
import Frame from './Frame.vue'
import { t } from './texts.js'

const props = defineProps({
  page: { type: String, required: true },
  title: { type: String, required: true },
  dark: Boolean,
  /** Of the screen the page should believe in. 0 is all there is. */
  width: { type: Number, default: 0 },
  /** Pixels around a page that has a width. */
  space: { type: Number, default: 16 },
  /** Gets where a link leads, and says whether it goes there. Without it, no link opens. */
  go: { type: Function, default: () => false },
})
const emit = defineEmits(['said'])
/** Between 0 and 1: how much smaller it is shown. */
const scale = defineModel('scale', { type: Number, default: 1 })
/** A page gets so long to load. */
const SLOW = 8000
/** After that it is asked this often whether it still does something, and has so long to answer. */
const PULSE = 2000
const SILENCE = 4000

const stage = useTemplateRef('stage')
const frame = useTemplateRef('frame')
const room = ref({ width: 0, height: 0 })
const trouble = ref('')
/** What it wanted and cannot have here: { note, text } with the name of a text. */
const wish = ref(null)
let timer

const sheet = computed(() => {
  if (!props.width) return {}
  const height = Math.max(0, room.value.height - 2 * props.space)
  return { position: 'absolute', top: `${props.space}px`, left: `${Math.max(props.space, (room.value.width - props.width * scale.value) / 2)}px`, width: `${props.width}px`, height: `${height / scale.value}px`, transform: `scale(${scale.value})` }
})
watch([room, () => props.width], () => (scale.value = props.width ? Math.min(1, Math.max(0.1, (room.value.width - 2 * props.space) / props.width)) : 1))

const observer = new ResizeObserver(([entry]) => (room.value = { width: entry.contentRect.width, height: entry.contentRect.height }))
onMounted(() => observer.observe(stage.value))
onBeforeUnmount(() => {
  observer.disconnect()
  clearTimeout(timer)
})

function wait(ms) {
  clearTimeout(timer)
  timer = setTimeout(() => (trouble.value = 'slow'), ms)
}
function begin() {
  trouble.value = ''
  wish.value = null
  wait(SLOW)
}
function pulse() {
  wait(SILENCE)
  frame.value?.tell({ alive: true })
}
watch(() => props.page, begin, { immediate: true })

function hear(message) {
  if (message.loaded || message.alive || message.left || message.flood) clearTimeout(timer)
  if (message.loaded || message.alive) {
    trouble.value = ''
    timer = setTimeout(pulse, PULSE)
  }
  if (message.left) trouble.value = 'went'
  if (message.flood) trouble.value = 'flood'
  if (message.link && !props.go(message.link)) wish.value = { note: 'link', text: message.link }
  if (message.note) wish.value = message
  emit('said', message)
}

/** From a box in the page to one on the stage. */
function toStage({ x, y, width, height }) {
  const { left, top } = sheet.value
  const k = props.width ? scale.value : 1
  return { x: (parseFloat(left) || 0) + x * k, y: (parseFloat(top) || 0) + y * k, width: width * k, height: height * k }
}

/** Whoever has the page may have a newer one. */
function again() {
  begin()
  frame.value.again()
  emit('said', { again: true })
}
defineExpose({ tell: (message) => frame.value?.tell(message), again })
</script>

<template>
  <div ref="stage" class="stage" :class="{ sized: width }">
    <!-- After it tried to leave, there is only an error page of the browser. -->
    <div v-show="trouble !== 'went'" class="sheet" :style="sheet"><Frame ref="frame" :page="page" :title="title" :dark="dark" @said="hear" /></div>
    <slot :place="toStage" :room="room" />
    <div v-if="trouble || wish" class="note">
      <Banner v-if="trouble" tone="warning" :text="t(trouble)"><Button size="small" @click="again">{{ t('reload') }}</Button></Banner>
      <Banner v-else :text="t(wish.note, wish)"><Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="wish = null" /></Banner>
    </div>
  </div>
</template>

<style scoped>
.stage {
  position: relative;
  min-width: 0;
  min-height: 0;
  height: 100%;
  overflow: hidden;
}

.sized {
  background: var(--color-inset);
}

.sheet {
  height: 100%;
  transform-origin: 0 0;
}

.sized .sheet {
  overflow: hidden;
  border-radius: var(--radius-8);
  box-shadow: 0 0 0 var(--border-thin) var(--color-border);
}

.note {
  position: absolute;
  inset: auto var(--space-16) var(--space-16);
}
</style>
