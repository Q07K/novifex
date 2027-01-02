<script setup>
// ![name](path) in a reply: the picture of the folder. One from the web is only named, because loading it would tell its
// server that this chat exists, and could carry something out in its address.
import { ExternalLink, FileText, FolderOpen, Image as ImageIcon, ImageOff, Maximize2 } from '../ui/icons.js'
import { computed, onBeforeUnmount, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { hostOf } from '../browser/addresses.js'
import { openOutside } from '../host.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import CopyPicture from './CopyPicture.vue'
import { drawn, sized, useFile, usePicture, useSeen } from './file-of.js'
import Look from './Look.vue'
import { fit, svgIn } from './shown.js'
import { nameOf, t } from './texts.js'

const props = defineProps({
  /** As `pictureIn` of shown.js gives it */
  from: { type: Object, required: true },
  name: { type: String, default: '' },
})
const inFolder = useFile(() => props.from.path)
const { folder, file, again, show, explore } = inFolder
const { picture: ofFile, size } = usePicture(inFolder)
/** The picture that stands in the text itself */
const own = shallowRef(null)
watch(() => props.from.data, async (data) => {
  own.value = null
  const load = async () => (/^data:image\/svg/i.test(data) ? drawn(svgIn(data)) : sized(data))
  if (data) own.value = await load().catch(() => ({ problem: 'noPicture' }))
}, { immediate: true })

const found = computed(() => (props.from.data ? own.value : ofFile.value))
const picture = computed(() => (found.value?.url ? found.value : null))
const place = computed(() => fit(picture.value?.width ?? size.value.width, picture.value?.height ?? size.value.height, 480, 360))
const title = computed(() => props.name || nameOf(props.from.path ?? '') || t('drawing'))
const isMissing = computed(() => props.from.path && folder.value && file.value === null)
const problem = computed(() => props.from.problem ?? found.value?.problem ?? (isMissing.value ? 'pictureMissing' : ''))
const large = ref(false)
// When the picture is back, nobody waits for the large view any more.
watch(picture, (now) => now || (large.value = false))

// Only our own chats tell when they changed a file. What another program makes is found by looking.
const root = useTemplateRef('root')
const seen = useSeen(root)
let timer
watch(() => isMissing.value && seen.value, (look) => {
  clearInterval(timer)
  if (look) timer = setInterval(() => document.hidden || again(), 2000)
}, { immediate: true })
onBeforeUnmount(() => clearInterval(timer))
</script>

<template>
  <span ref="root" class="shown">
    <span v-if="from.web" class="line">
      <ImageIcon :size="16" aria-hidden="true" /><span>{{ [name, t('pictureWeb', { host: hostOf(from.web) })].filter(Boolean).join(' · ') }}</span>
      <Button size="small" :icon="ExternalLink" :title="from.web" @click="attempt(() => openOutside(from.web))">{{ t('openOutside') }}</Button>
    </span>
    <span v-else-if="problem" class="line">
      <ImageOff :size="16" aria-hidden="true" /><span>{{ t(problem, { path: from.path ?? title, line: found?.line }) }}</span>
      <Button v-if="file" size="small" :icon="FileText" @click="show()">{{ t('openFile') }}</Button>
    </span>
    <span v-else-if="from.path && !folder">{{ name || from.path }}</span>
    <template v-else>
      <span class="frame" :class="{ small: place.width < 200 || place.height < 64 }" :style="{ width: `${place.width}px`, aspectRatio: `${place.width} / ${place.height}` }" :aria-busy="!picture">
        <template v-if="picture">
          <button type="button" class="picture" :aria-label="t('large', { name: title })" @click="large = true"><span class="ground"><img :src="picture.url" alt="" draggable="false" /></span></button>
          <span class="tools">
            <Button kind="quiet" size="small" :icon="Maximize2" :label="t('enlarge')" @click="large = true" />
            <Button v-if="file" kind="quiet" size="small" :icon="FileText" :label="t('openFile')" @click="show()" />
            <CopyPicture small :picture="picture" />
            <Button v-if="file && explore" kind="quiet" size="small" :icon="FolderOpen" :label="t('explore')" @click="attempt(explore)" />
          </span>
        </template>
      </span>
      <span class="caption muted name">{{ title }}</span>
    </template>
    <Look v-if="large && picture" :name="title" :picture="picture" @close="large = false">
      <template #tools>
        <Button v-if="file" kind="quiet" :icon="FileText" :label="t('openFile')" @click="(large = false), show()" />
        <CopyPicture :picture="picture" />
        <Button v-if="file && explore" kind="quiet" :icon="FolderOpen" :label="t('explore')" @click="attempt(explore)" />
      </template>
    </Look>
  </span>
</template>

<style scoped>
.shown {
  display: inline-grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
  justify-items: start;
  max-width: 100%;
  vertical-align: top;
}

.line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4) var(--space-8);
  padding: var(--space-4) var(--space-8);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  color: var(--color-text-muted);
  font: var(--text-ui);
}

.line > span {
  flex: 1 1 200px;
  min-width: 0;
}

.frame {
  position: relative;
  display: block;
  max-width: 100%;
}

.picture {
  display: block;
  width: 100%;
  height: 100%;
  overflow: hidden;
  padding: 0;
  border: 0;
  border-radius: var(--radius-8);
  cursor: zoom-in;
}

/* Over the picture, which has just the space that it needs. */
.picture::after {
  position: absolute;
  inset: 0;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
  content: '';
}

/* Most pictures without a ground of their own are made for a light page. */
.ground {
  display: block;
  height: 100%;
  background: var(--color-canvas);
  color-scheme: light;
}

.frame[aria-busy='true'] {
  border-radius: var(--radius-8);
  background: var(--color-inset);
}

img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.tools {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
  display: flex;
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-4);
  background: var(--color-raised);
}

.frame:not(:hover, :focus-within) > .tools {
  opacity: 0;
}

/* They would cover all of a small picture. The large view has them, too. */
.small > .tools {
  display: none;
}

.name {
  overflow-wrap: anywhere;
}
</style>
