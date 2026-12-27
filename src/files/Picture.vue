<script setup>
// A picture or an SVG, as large as there is room for it or as large as it is.
import { computed, ref, watch } from 'vue'
import Button from '../ui/Button.vue'
import { sizeOfSvg, sizeText } from './kinds.js'
import { t } from './texts.js'

const props = defineProps({
  url: { type: String, required: true },
  path: { type: String, required: true },
  /** In bytes. */
  size: { type: Number, required: true },
  /** The text of an SVG, which may say its size. */
  svg: { type: String, default: '' },
})
const whole = ref(false)
const broken = ref(false)
/** { width, height } in pixels. */
const own = ref(null)
watch(() => props.url, () => (broken.value = false))
const stated = computed(() => (props.svg ? sizeOfSvg(props.svg) : null))
const size = computed(() => stated.value ?? own.value)
const loaded = ({ target }) => (own.value = { width: target.naturalWidth, height: target.naturalHeight })
</script>

<template>
  <div class="picture">
    <p v-if="broken" class="broken muted" role="status">{{ t(svg ? 'brokenSvg' : 'broken') }}</p>
    <div v-else class="place" :class="{ whole }" tabindex="0">
      <img :src="url" :alt="path" :style="size && { '--w': size.width, '--h': size.height }" @load="loaded" @error="broken = true" />
    </div>
    <footer>
      <span class="muted caption numbers">{{ [!broken && size && `${size.width} × ${size.height} px`, sizeText(props.size)].filter(Boolean).join(' · ') }}</span>
      <div v-if="!broken" role="group" :aria-label="t('zoom')">
        <Button kind="quiet" size="small" class="toggle" :aria-pressed="!whole" @click="whole = false">{{ t('fit') }}</Button>
        <Button kind="quiet" size="small" class="toggle" :aria-pressed="whole" @click="whole = true">{{ t('whole') }}</Button>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.picture {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
}

.place {
  container-type: size;
  display: grid;
  min-height: 0;
  padding: var(--space-16);
  overflow: hidden;
  background: var(--color-inset);
}

.place:focus-visible {
  outline-offset: -2px;
}

img {
  display: block;
  /* An SVG often has a shape but no size, and would then fill everything. */
  width: min(var(--w) * 1px, 100cqi, 100cqb * var(--w) / var(--h));
  aspect-ratio: var(--w) / var(--h);
  margin: auto;
  /* Squares show where one can see through. They are light in the dark, too: most drawings are made for a light ground. */
  color-scheme: light;
  background: repeating-conic-gradient(var(--color-active) 0 25%, var(--color-canvas) 0 50%) 0 0 / 16px 16px;
}

.whole {
  overflow: auto;
}

.whole img {
  width: calc(var(--w) * 1px);
}

.broken {
  margin: auto;
  padding: var(--space-24);
  text-align: center;
}

footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: var(--control-large);
  padding: 0 var(--space-8) 0 var(--space-16);
  box-shadow: inset 0 var(--border-thin) 0 var(--color-border);
}

@media (forced-colors: active) {
  footer {
    border-block-start: var(--border-thin) solid;
  }
}

[role='group'] {
  display: flex;
  gap: var(--space-4);
}

.toggle[aria-pressed='true'] {
  background: var(--tint-picked);
}
</style>
