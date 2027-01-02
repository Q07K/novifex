<script setup>
// A film or a sound. It goes on while another tab is in front, and ends with its own. What cannot be played says so, with
// the way out of the slot.
import { FileQuestionMark, Maximize, Minimize, Music, Pause, Play, RotateCw, Volume2, VolumeX } from '../ui/icons.js'
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef, useTemplateRef, watch } from 'vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import { sizeText, timeText } from './kinds.js'
import { filmOf, MOST } from './media.js'
import { place } from './place.js'
import { t } from './texts.js'
import { nameOf } from './tree.js'

const props = defineProps({
  folder: { type: String, required: true },
  /** As files.rs has it. */
  content: { type: Object, required: true },
})
/** For the arrow keys, in seconds. */
const STEP = 5
/** Before that, a word about loading would only flicker. */
const SLOW = 300

const frame = useTemplateRef('frame')
const film = useTemplateRef('film')
const url = ref('')
/** From 0 to 1, or null if there is nothing to say about it. */
const loaded = ref(null)
/** {title, text, again} */
const problem = shallowRef(null)
const about = computed(() => `${nameOf(props.content.path)} · ${sizeText(props.content.size)}`)

const START = { now: 0, all: 0, playing: false, width: 0, height: 0, ready: false }
const at = reactive({ ...START })

let turn = 0
function drop() {
  turn++
  // Without this it could be heard until its memory is cleared.
  film.value?.pause()
  if (url.value) URL.revokeObjectURL(url.value)
  url.value = ''
}
async function load() {
  drop()
  const mine = turn
  const { content, folder } = props
  problem.value = loaded.value = null
  Object.assign(at, START)
  if (content.size > MOST) return void (problem.value = { title: t('tooLarge'), text: t('tooLargeText', { name: nameOf(content.path), size: sizeText(content.size), most: sizeText(MOST) }) })
  const since = performance.now()
  try {
    const blob = await filmOf(folder, content, (part) => {
      if (mine === turn && performance.now() - since > SLOW) loaded.value = part
      return mine === turn
    })
    if (blob && mine === turn) url.value = URL.createObjectURL(blob)
  } catch (error) {
    if (mine === turn) problem.value = { title: t('unread'), text: error.turned ? t('turned') : error.message, again: true }
  }
  if (mine === turn) loaded.value = null
}

/** What a program records on the way often does not say how long it is. */
const isLong = computed(() => Number.isFinite(at.all) && at.all > 0)
const isSound = computed(() => at.ready && !at.width)
function know({ target }) {
  Object.assign(at, { all: target.duration, width: target.videoWidth, height: target.videoHeight, ready: true })
  target.volume = place.loud
}
const fail = () => url.value && (problem.value = { title: t('unplayable'), text: about.value })
const toggle = () => (film.value.paused ? film.value.play().catch(() => {}) : film.value.pause())
function seek(to) {
  if (isLong.value) film.value.currentTime = at.now = Math.min(Math.max(to, 0), at.all)
}
function setLoud(value) {
  Object.assign(place, { loud: value, mute: value === 0 })
}
watch(() => place.loud, (loud) => film.value && (film.value.volume = loud))
const silent = computed(() => place.mute || place.loud === 0)
const turnSound = () => Object.assign(place, silent.value ? { mute: false, loud: place.loud || 1 } : { mute: true })

const full = ref(false)
const setFull = () => (full.value ? document.exitFullscreen() : frame.value.requestFullscreen().catch(() => {}))
const seeFull = () => (full.value = document.fullscreenElement === frame.value)

function key(event) {
  if (event.ctrlKey || event.altKey || event.metaKey || !at.ready) return
  const step = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key]
  if (step && !event.target.closest('.loud')) seek(at.now + step)
  else if (event.key === ' ' && !event.target.closest('button')) toggle()
  else return
  event.preventDefault()
}

onMounted(() => document.addEventListener('fullscreenchange', seeFull))
onBeforeUnmount(() => {
  document.removeEventListener('fullscreenchange', seeFull)
  drop()
})
watch(() => props.content, load, { immediate: true })
</script>

<template>
  <Empty v-if="problem" :icon="FileQuestionMark" :title="problem.title" :text="problem.text">
    <Button v-if="problem.again" :icon="RotateCw" @click="load">{{ t('again') }}</Button>
    <slot />
  </Empty>
  <div v-else ref="frame" class="player" @keydown="key">
    <div class="stage fills" tabindex="0" @click="at.ready && toggle()">
      <p v-if="loaded !== null" class="muted numbers" role="status">{{ t('loading') }} {{ Math.floor(loaded * 100) }}%</p>
      <div v-if="isSound" class="sound"><Music :size="24" aria-hidden="true" /><span class="muted">{{ about }}</span></div>
      <video
        v-if="url" v-show="at.width" ref="film" :src="url" :muted="place.mute" :aria-label="content.path" playsinline
        @loadedmetadata="know" @durationchange="at.all = $event.target.duration" @timeupdate="at.now = $event.target.currentTime"
        @play="at.playing = true" @pause="at.playing = false" @error="fail"
      />
    </div>
    <footer>
      <Button kind="quiet" :icon="at.playing ? Pause : Play" :label="t(at.playing ? 'pause' : 'play')" :disabled="!at.ready" @click="toggle" />
      <span class="caption numbers">{{ timeText(at.now) }}</span>
      <input
        type="range" class="way" min="0" :max="isLong ? at.all : 1" step="any" :value="isLong ? at.now : 0" :disabled="!isLong" :style="{ '--part': isLong ? at.now / at.all : 0 }"
        :aria-label="t('seek')" :aria-valuetext="isLong ? t('timeOf', { now: timeText(at.now), all: timeText(at.all) }) : null" @input="seek(Number($event.target.value))"
      />
      <span class="caption numbers muted all">{{ isLong ? timeText(at.all) : '' }}</span>
      <Button kind="quiet" :icon="silent ? VolumeX : Volume2" :label="t(silent ? 'unmute' : 'mute')" @click="turnSound" />
      <input type="range" class="loud" min="0" max="1" step="0.05" :value="silent ? 0 : place.loud" :style="{ '--part': silent ? 0 : place.loud }" :aria-label="t('loud')" @input="setLoud(Number($event.target.value))" />
      <Button v-if="at.width" kind="quiet" :icon="full ? Minimize : Maximize" :label="t(full ? 'unfill' : 'fill')" @click="setFull" />
    </footer>
  </div>
</template>

<style scoped>
.player {
  container-type: inline-size;
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
}

.stage {
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  min-height: 0;
  overflow: hidden;
  background: var(--color-inset);
}

.stage:focus-visible {
  outline-offset: -2px;
}

/* A small one keeps its size. */
video {
  max-width: 100%;
  max-height: 100%;
  margin: auto;
}

.player:fullscreen video {
  width: 100%;
  height: 100%;
}

.stage > p,
.sound {
  margin: auto;
}

.sound {
  display: grid;
  gap: var(--space-8);
  padding: var(--space-24);
  justify-items: center;
  text-align: center;
  overflow-wrap: anywhere;
}

footer {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-large);
  padding: 0 var(--space-8);
  background: var(--color-surface);
}

@media (forced-colors: active) {
  footer {
    border-block-start: var(--border-thin) solid;
  }
}

/* The engines draw these in their own way, so nothing of theirs is left. */
input {
  --thumb: var(--space-12);
  flex: 1;
  min-width: var(--space-48);
  height: var(--control-small);
  margin: 0;
  border-radius: var(--radius-4);
  appearance: none;
  background: transparent;
}

.loud {
  flex: 0 0 var(--space-64);
}

/* Two flat colours that meet under the thumb. */
input::-webkit-slider-runnable-track {
  height: var(--space-4);
  border-radius: var(--radius-full);
  background: linear-gradient(to right, var(--color-accent) calc(var(--thumb) / 2 + var(--part) * (100% - var(--thumb))), var(--color-border-control) 0);
}

input::-webkit-slider-thumb {
  width: var(--thumb);
  height: var(--thumb);
  margin-top: calc((var(--space-4) - var(--thumb)) / 2);
  border: var(--border-thin) solid transparent;
  border-radius: var(--radius-full);
  appearance: none;
  background: var(--color-accent);
}

input:disabled::-webkit-slider-thumb {
  background: var(--color-text-disabled);
}

@media (forced-colors: active) {
  input::-webkit-slider-runnable-track {
    border: var(--border-thin) solid;
  }

  input::-webkit-slider-thumb {
    background: Highlight;
    forced-color-adjust: none;
  }
}

@container (width < 400px) {
  .loud {
    display: none;
  }
}

@container (width < 260px) {
  .all {
    display: none;
  }
}
</style>
