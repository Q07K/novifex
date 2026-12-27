<script setup>
// The design as it was before the last request, on a canvas of its own that cannot change anything.
import { createDefaultEditorState, createDocumentGraph, createEditor } from '@open-pencil/core'
import { provideEditor } from '@open-pencil/vue'
import { CanvasRoot, CanvasSurface } from '@open-pencil/vue/canvas'
import { onUnmounted, reactive, ref } from 'vue'
import { parse } from './session.js'
import { t } from './words.js'

const props = defineProps({ session: { type: Object, required: true } })
const { state } = props.session.editor
const VIEW = ['panX', 'panY', 'zoom']
const see = (from, to) => VIEW.forEach((key) => (to[key] = from[key]))

const empty = createDocumentGraph('design', 'light')
const editor = createEditor({ graph: empty, state: reactive(createDefaultEditorState(empty.getPages()[0].id)) })
editor.setReadOnly(true)
provideEditor(editor)
const problem = ref('')
const shown = ref(false)
let gone = false

async function ready() {
  try {
    const graph = await parse(props.session.before.bytes)
    if (gone) return
    editor.replaceGraph(graph)
    await editor.switchPage(graph.getNode(state.currentPageId) ? state.currentPageId : graph.getPages()[0].id)
    see(state, editor.state)
    shown.value = true
    editor.requestRender()
  } catch (error) {
    problem.value = error.message
  }
}

onUnmounted(() => {
  gone = true
  // Both show the same place, so that the eye can compare.
  if (shown.value) see(editor.state, state)
  props.session.editor?.requestRepaint()
  editor.releaseGraphResources()
  editor.dispose()
})
</script>

<template>
  <div class="before">
    <CanvasRoot :show-rulers="false" @ready="ready" @failed="(error) => (problem = error?.message ?? String(error))">
      <CanvasSurface class="surface" tabindex="0" :aria-label="t('before')" />
    </CanvasRoot>
    <p v-if="problem" role="alert">{{ problem }}</p>
    <p v-else-if="!shown" class="muted" role="status">{{ t('opening') }}</p>
  </div>
</template>

<style scoped>
.before {
  background: var(--color-canvas);
}

.surface {
  width: 100%;
  height: 100%;
}

p {
  position: absolute;
  inset: var(--space-16);
}
</style>
