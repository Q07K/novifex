<script setup>
// Which page of the project? A field that finds them by name, and the pages it found.
import { AppWindow } from '../ui/icons.js'
import { onBeforeUnmount, ref, watch } from 'vue'
import { ask } from '../engine.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Field from '../ui/Field.vue'
import { PAGE } from './bring.js'
import { t } from './texts.js'

const props = defineProps({ folder: { type: String, required: true } })
const emit = defineEmits(['pick'])
const name = ref('')
const files = ref(null)
const problem = ref('')

let turn = 0
async function find() {
  const now = ++turn
  try {
    const found = await ask('design', 'files', { folder: props.folder, page: name.value })
    if (now !== turn) return
    files.value = found
    problem.value = ''
  } catch (failed) {
    if (now === turn) problem.value = failed.message
  }
}
let timer
watch([name, () => props.folder], () => {
  clearTimeout(timer)
  timer = setTimeout(find, 150)
})
find()
onBeforeUnmount(() => clearTimeout(timer))

/** Enter takes the whole path that was typed, also of a page that the list leaves out, or else the first one found. */
function first() {
  const typed = name.value.trim().replaceAll('\\', '/')
  const path = PAGE.test(typed) && !files.value?.length ? typed : files.value?.[0]
  if (path) emit('pick', path)
}
</script>

<template>
  <div class="start">
    <Empty :icon="AppWindow" :title="t('noFile')" :text="t('noFileText')" />
    <Field v-slot="{ id }" :label="t('findPage')">
      <input :id="id" v-model="name" class="input" type="search" :placeholder="t('findPagePlace')" spellcheck="false" @keydown.enter="$event.isComposing || first()" />
    </Field>
    <section :aria-label="t('pages')">
      <Banner v-if="problem" tone="danger" :text="problem"><Button @click="find">{{ t('again') }}</Button></Banner>
      <p v-else-if="files && !files.length" class="muted" role="status">{{ t(name.trim() ? 'noSuchPage' : 'noPages') }}</p>
      <button v-for="file in files" :key="file" type="button" class="row" @click="emit('pick', file)">
        <AppWindow :size="16" aria-hidden="true" /><span class="clip" :title="file">{{ file }}</span>
      </button>
    </section>
  </div>
</template>

<style scoped>
.start {
  display: grid;
  gap: var(--space-24);
  align-content: start;
  width: min(100%, calc(var(--layout-reading) + 2 * var(--space-24)));
  height: 100%;
  margin: 0 auto;
  padding: var(--space-24);
  overflow: auto;
}

section {
  display: grid;
  gap: var(--space-4);
}
</style>
