<script setup>
// What the bar says about the one file of a page. The tab has its name already, so this is where the file is: its path in the project
// or, for a file at the top of it, the branch and the folder.
import InCopy from './InCopy.vue'
import Place from './Place.vue'

defineProps({ folder: { type: String, required: true }, path: { type: String, required: true } })
</script>

<template>
  <Place v-if="!path.includes('/')" :folder="folder" />
  <span v-else class="file"><span class="path clip" :title="path">{{ path }}</span><InCopy :folder="folder" /></span>
</template>

<style scoped>
.file {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

.path {
  font: var(--text-heading);
}
</style>
