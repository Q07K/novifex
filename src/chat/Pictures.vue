<script setup>
// The pictures of a message: small, and large after a click.
import { ImageOff, X } from '../ui/icons.js'
import { reactive, ref, watch } from 'vue'
import { ask } from '../engine.js'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { t } from './pictures.js'

const props = defineProps({ pictures: { type: Array, required: true }, change: Boolean })
const emit = defineEmits(['remove'])
/** By name: an address for the browser, or '' if the picture is gone. */
const urls = reactive({})
watch(() => props.pictures.map(({ name }) => name), (names) => {
  for (const name of names.filter((name) => !(name in urls))) {
    ask('chat', 'picture', { name }).then((url) => (urls[name] = url), () => (urls[name] = ''))
  }
}, { immediate: true })
const large = ref(null)
</script>

<template>
  <ul>
    <li v-for="p in pictures" :key="p.id">
      <!-- The size is known before the picture is there, so nothing jumps. -->
      <button type="button" class="picture" :aria-label="t('large', { name: p.title })" :title="p.title" :style="{ aspectRatio: `${p.width} / ${p.height}` }" @click="large = p">
        <img v-if="urls[p.name]" :src="urls[p.name]" alt="" draggable="false" />
        <ImageOff v-else-if="urls[p.name] === ''" :size="16" aria-hidden="true" />
      </button>
      <Button v-if="change" class="remove" size="small" :icon="X" :label="t('remove', { name: p.title })" @click="emit('remove', p.id)" />
    </li>
  </ul>
  <!-- A message hides its buttons until the mouse is over it. That is not meant for these. -->
  <Teleport v-if="large" to="body">
    <Dialog wide :title="large.title" @close="large = null">
      <img v-if="urls[large.name]" class="large" :src="urls[large.name]" :alt="large.title" />
      <p v-else>{{ t('gone') }}</p>
      <template #actions><Button autofocus @click="large = null">{{ t('close') }}</Button></template>
    </Dialog>
  </Teleport>
</template>

<style scoped>
ul {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
  padding: 0;
  list-style: none;
}

li {
  position: relative;
  max-width: 100%;
}

.picture {
  display: grid;
  place-items: center;
  height: var(--space-64);
  min-width: var(--space-40);
  max-width: 100%;
  overflow: hidden;
  padding: 0;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
  background: var(--color-canvas);
  cursor: zoom-in;
}

.picture > img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.remove {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
}

.large {
  display: block;
  max-width: 100%;
  max-height: calc(100vh - 240px);
  margin: 0 auto;
}
</style>
