<script setup>
// A block of code. What can be drawn is drawn as soon as it is finished, with a way to its code.
import { Maximize2, OctagonX, SquareTerminal } from '../ui/icons.js'
import { computed, inject, ref } from 'vue'
import { putInto } from '../terminal/into.js'
import Button from '../ui/Button.vue'
import Copy from './Copy.vue'
import CopyPicture from './CopyPicture.vue'
import { drawn } from './file-of.js'
import Look from './Look.vue'
import ShownPage from './ShownPage.vue'
import { commandsIn, drawnAs, fit, isPage, isShell } from './shown.js'
import { t } from './texts.js'

const props = defineProps({
  text: { type: String, required: true },
  language: { type: String, default: '' },
  /** Its end is not written yet. */
  open: Boolean,
})
const chat = inject('chat', null)
const folder = computed(() => chat?.view.value?.card.folder)

const wanted = computed(() => (props.open ? '' : drawnAs(props.language, props.text)))
const svg = computed(() => (wanted.value === 'svg' ? drawn(props.text) : null))
/** A piece of a page can hold an <svg> that is none on its own. */
const kind = computed(() => (svg.value?.problem && /^html$/i.test(props.language) ? 'html' : wanted.value))
/** The wrong line of a diagram, 0 if nobody knows which */
const wrong = ref(null)
const problem = computed(() => {
  if (kind.value === 'svg' && svg.value.problem) return t(svg.value.problem, { line: svg.value.line })
  return wrong.value === null ? '' : t(wrong.value ? 'diagramLine' : 'diagramWrong', { line: wrong.value })
})
/** What the person chose, or null */
const chosen = ref(null)
const isDrawn = computed(() => Boolean(kind.value) && !problem.value && (chosen.value ?? (kind.value !== 'html' || isPage(props.text))))
/** With the space around it 80 to 480 high. An SVG stays sharp, so a small one may grow. */
const size = computed(() => {
  const { width, height } = svg.value
  const part = Math.max(1, Math.min(56 / height, 640 / width))
  return fit(width * part, height * part, 1920, 456)
})
const large = ref(false)
const title = computed(() => t({ svg: 'drawing', mermaid: 'diagram', html: 'page' }[kind.value]))
</script>

<template>
  <figure>
    <figcaption>
      <span class="clip language">{{ language }}</span>
      <div v-if="kind && !problem" class="switch" role="group" :aria-label="t('showAs')">
        <button type="button" :aria-pressed="isDrawn" @click="chosen = true">{{ t(kind === 'html' ? 'page' : 'drawing') }}</button>
        <button type="button" :aria-pressed="!isDrawn" @click="chosen = false">{{ t('code') }}</button>
      </div>
      <Button v-if="isDrawn" kind="quiet" size="small" :icon="Maximize2" :label="t('enlarge')" @click="large = true" />
      <Button v-if="folder && isShell(language) && !open" kind="quiet" size="small" :icon="SquareTerminal" @click="putInto(folder, commandsIn(text), chat.id)">{{ t('toTerminal') }}</Button>
      <Copy :text="text" />
    </figcaption>
    <p v-if="problem" class="problem caption"><OctagonX :size="16" aria-hidden="true" />{{ problem }}</p>
    <button v-if="isDrawn && kind === 'svg'" type="button" class="picture" :aria-label="t('large', { name: title })" @click="large = true">
      <span class="ground"><img :src="svg.url" alt="" draggable="false" :style="{ width: `${size.width}px`, aspectRatio: `${size.width} / ${size.height}` }" /></span>
    </button>
    <ShownPage v-else-if="isDrawn" :kind="kind" :text="text" @wrong="wrong = $event" />
    <pre v-else tabindex="0">{{ text }}</pre>
    <Look v-if="large" :name="title" :picture="kind === 'svg' ? svg : null" @close="large = false">
      <ShownPage v-if="kind !== 'svg'" large :kind="kind" :text="text" />
      <template v-if="kind === 'svg'" #tools><CopyPicture :picture="svg" /></template>
    </Look>
  </figure>
</template>

<style scoped>
figure {
  overflow: hidden;
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  background: var(--color-inset);
}

figcaption {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-medium);
  padding: var(--space-4) var(--space-4) var(--space-4) var(--space-12);
  color: var(--color-text-muted);
  font: var(--text-caption);
}

.language {
  flex: 1;
}

.switch {
  display: flex;
  border-radius: var(--radius-4);
  background: var(--color-canvas);
}

.switch > button {
  height: var(--control-small);
  padding: 0 var(--space-8);
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  background: transparent;
  font-weight: var(--weight-medium);
  white-space: nowrap;
}

.switch > button:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.switch > button:hover {
  background: var(--color-hover);
}

.switch > [aria-pressed='true'] {
  --line: var(--color-border-control);
  background: var(--color-raised);
  color: var(--color-text);
}

.problem {
  display: flex;
  gap: var(--space-4);
  max-width: none;
  padding: 0 var(--space-12) var(--space-8);
  color: var(--color-text-muted);
}

.problem > svg {
  flex: none;
}

.picture {
  display: block;
  width: 100%;
  padding: 0;
  border: 0;
  cursor: zoom-in;
}

.picture:focus-visible {
  outline-offset: -2px;
}

/* Most drawings without a ground of their own are made for a light page. */
.ground {
  display: grid;
  place-items: center;
  min-height: 80px;
  padding: var(--space-12);
  background: var(--color-canvas);
  color-scheme: light;
}

img {
  display: block;
  max-width: 100%;
}

pre {
  /* The scrollbar has its room below at all times, so the block does not grow when it appears. */
  overflow-x: scroll;
  padding: var(--space-4) var(--space-12) 0;
  tab-size: 4;
}

pre:focus-visible {
  outline-offset: -2px;
}
</style>
