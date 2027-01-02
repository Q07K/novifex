<script setup>
// A file that a turn made, with a small picture of it if it is one.
import { AppWindow, FileText, ImageOff, PenTool } from '../ui/icons.js'
import { computed, inject, ref, useTemplateRef, watch } from 'vue'
import Button from '../ui/Button.vue'
import CopyPicture from './CopyPicture.vue'
import { useFile, usePicture, useSeen } from './file-of.js'
import Look from './Look.vue'
import { nameOf, t } from './texts.js'

const props = defineProps({
  path: { type: String, required: true },
  /** As `kindOf` of made.js gives it */
  kind: { type: String, required: true },
})
const chat = inject('chat')
const isPicture = props.kind === 'picture'
const { folder, file, show } = useFile(() => props.path)
const large = ref(false)
const root = useTemplateRef('root')
/** Many cards can stand below one turn. A picture is only kept while somebody can see it. */
const near = isPicture ? useSeen(root, '150%') : ref(false)
const picture = isPicture ? usePicture({ folder, file: computed(() => (near.value || large.value ? file.value : null)) }).picture : ref(null)
// When a picture is back, nobody waits for the large view any more.
watch(() => picture.value?.url, (url) => url || (large.value = false))
const icon = { page: AppWindow, design: PenTool, text: FileText }[props.kind]
const name = computed(() => nameOf(props.path))
/** Two files of one name can be told apart by it. */
const place = computed(() => props.path.slice(0, -name.value.length - 1))

function open() {
  const pane = { page: 'preview', design: 'canvas' }[props.kind]
  if (pane) chat.show({ pane, folder: folder.value, path: props.path, chat: chat.id })
  else if (file.value) show()
}
</script>

<template>
  <div ref="root" class="card">
    <button v-if="picture?.url" type="button" class="picture" :aria-label="t('large', { name })" @click="large = true"><span class="ground"><img :src="picture.url" alt="" draggable="false" /></span></button>
    <span v-else-if="isPicture" class="picture none"><ImageOff v-if="picture" :size="24" aria-hidden="true" /></span>
    <component :is="icon" v-else :size="24" aria-hidden="true" />
    <span class="name"><span class="clip" :title="path">{{ name }}</span><span v-if="place" class="caption muted clip">{{ place }}</span></span>
    <Button size="small" :aria-label="t('openOf', { name })" @click="open">{{ t('open') }}</Button>
    <Look v-if="large && picture?.url" :name="name" :picture="picture" @close="large = false">
      <template #tools>
        <Button kind="quiet" :icon="FileText" :label="t('openFile')" @click="(large = false), open()" />
        <CopyPicture :picture="picture" />
      </template>
    </Look>
  </div>
</template>

<style scoped>
.card {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  height: 100%;
  min-height: var(--space-48);
  padding: var(--space-8);
  border: 0;
  --line: var(--color-border);
  border-radius: var(--radius-8);
}

.card:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.card > svg {
  flex: none;
  color: var(--color-text-muted);
}

.picture {
  flex: 0 0 100%;
  height: 96px;
  overflow: hidden;
  padding: 0;
  border: 0;
  border-radius: var(--radius-4);
}

button.picture {
  cursor: zoom-in;
}

.none {
  display: grid;
  place-items: center;
  background: var(--color-inset);
  color: var(--color-text-muted);
}

/* Most pictures without a ground of their own are made for a light page. */
.ground {
  display: block;
  height: 100%;
  background: var(--color-canvas);
  color-scheme: light;
}

img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.name {
  display: grid;
  flex: 1;
  min-width: 0;
}
</style>
