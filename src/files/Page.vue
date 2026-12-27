<script setup>
// A Markdown or HTML file drawn as a page, locked away as every page that a model may have written.
import { computed, onUnmounted, ref, shallowRef, watch } from 'vue'
import { bring, follow } from '../design/bring.js'
import { toPage } from '../design/page.js'
import Stage from '../design/Stage.vue'
import { ask } from '../engine.js'
import { state } from '../store.js'
import Banner from '../ui/Banner.vue'
import { keepFresh } from './fresh.js'
import { t } from './texts.js'

const props = defineProps({
  folder: { type: String, required: true },
  path: { type: String, required: true },
  text: { type: String, required: true },
  /** "markdown" or "html" */
  kind: { type: String, required: true },
})
const emit = defineEmits(['show'])

/** { page, missing } */
const shown = shallowRef(null)
const problem = ref('')
let turn = 0
async function read() {
  const now = ++turn
  const { folder, path, text, kind } = props
  const file = (one) => ask('design', 'read_file', { folder, path: one }).then(({ base64 }) => base64)
  try {
    const next = await bring(await toPage(kind, text), path, file)
    if (now !== turn) return
    // The same page again would only start anew.
    if (next.page !== shown.value?.page) shown.value = next
    problem.value = ''
  } catch (error) {
    if (now === turn) problem.value = error.message
  }
}
// What the page loads can change, too. Looking at all of it every two seconds would be too much.
keepFresh((all) => all && read())
watch(() => [props.path, props.text], read)

const system = matchMedia('(prefers-color-scheme: dark)')
const isDark = ref(system.matches)
const turned = () => (isDark.value = system.matches)
system.addEventListener('change', turned)
onUnmounted(() => system.removeEventListener('change', turned))
const dark = computed(() => (state.settings.values.screen?.theme || (isDark.value ? 'dark' : 'light')) === 'dark')

/** The page only says where a link leads. Without a person who just clicked, a script of it asked for that. */
function go(link) {
  const path = navigator.userActivation.isActive && follow(props.path, link)
  if (path) emit('show', path)
  return Boolean(path)
}
</script>

<template>
  <div class="page">
    <Banner v-if="problem" class="word" tone="danger" :text="problem" />
    <Banner v-else-if="shown?.missing.length" class="word" tone="warning" :text="t('missing', { files: shown.missing.slice(0, 5).join(', ') })" />
    <Stage v-if="shown" :page="shown.page" :title="path" :dark="dark" :go="go" />
  </div>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
}

.page > :deep(.stage) {
  grid-row: 2;
}

.word {
  margin: var(--space-8) var(--space-16);
}
</style>
