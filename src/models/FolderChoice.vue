<script setup>
// A folder that was worked in before, or another one: <FolderChoice v-model="folder" />
import { FolderOpen } from '../ui/icons.js'
import { computed } from 'vue'
import { pickFolder } from '../host.js'
import { labelsOf } from '../projects/labels.js'
import { projectAt } from '../projects/projects.js'
import { attempt, foldersIn, state } from '../store.js'
import Button from '../ui/Button.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import Select from '../ui/Select.vue'

const folder = defineModel({ type: String })
const t = words({ en: { folder: 'Folder', none: 'Choose a folder', other: 'Another folder' }, ko: { folder: '폴더', none: '폴더를 고르세요', other: '다른 폴더' } })

const folders = computed(() => [...new Set([folder.value, ...foldersIn(state.cards)].filter(Boolean))].sort())
const labels = computed(() => labelsOf(folders.value, projectAt))

async function pick() {
  const picked = await attempt(pickFolder)
  if (picked) folder.value = picked
}
</script>

<template>
  <div class="choose">
    <Field v-slot="{ id }" :label="t('folder')">
      <Select :id="id" v-model="folder">
        <option value="" disabled>{{ t('none') }}</option>
        <option v-for="path in folders" :key="path" :value="path" :title="path">{{ labels[path] }}</option>
      </Select>
    </Field>
    <Button :icon="FolderOpen" @click="pick">{{ t('other') }}</Button>
  </div>
</template>

<style scoped>
.choose {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: end;
  gap: var(--space-8);
}
</style>
