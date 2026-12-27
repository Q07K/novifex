<script setup>
// A path in a text of the model. It only leads somewhere if the folder has such a file.
import { useFile } from './file-of.js'

const props = defineProps({ path: { type: String, required: true }, line: { type: Number, default: 0 } })
const { file, show } = useFile(() => props.path)

function go({ type, ctrlKey }) {
  // Whoever selects the text with the mouse does not want to go there.
  if (type !== 'click' || document.getSelection().isCollapsed) show({ line: props.line, alone: ctrlKey })
}
</script>

<template>
  <!-- Without an address, so that nothing but this click can open it. -->
  <a v-if="file" role="link" tabindex="0" :title="line ? `${file.path}:${line}` : file.path" @click="go" @keydown.enter="go"><slot /></a>
  <span v-else :title="path"><slot /></span>
</template>

<style scoped>
a {
  cursor: pointer;
  text-decoration: underline;
}
</style>
