<script setup>
// The pane of a design file: which file, whether it is open, and what to do if it is not. Board.vue shows an open one.
import { CircleArrowOutUpRight, FileQuestionMark, OctagonX, FolderOpen } from '../ui/icons.js'
import { computed, defineAsyncComponent, onUnmounted, shallowRef, watch } from 'vue'
import { fromEngine } from '../engine-words.js'
import { pickFolder } from '../host.js'
import FilePath from '../projects/FilePath.vue'
import Place from '../projects/Place.vue'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Pane from '../ui/Pane.vue'
import Start from './Start.vue'
import { t } from './words.js'

const props = defineProps({ at: { type: Object, required: true } })
// Loaded only when a design is opened. It is large.
const OpenDesign = defineAsyncComponent(() => import('./OpenDesign.vue'))

const session = shallowRef(null)
const folder = computed(() => props.at.folder || state.cards[props.at.chat]?.folder || '')
const status = computed(() => session.value?.status ?? 'loading')
let count = 0
/** Why a new design could not be made: {path, why}. The first page says it, next to the name. */
const refused = shallowRef(null)

function letGo() {
  const { value } = session
  if (!value) return
  session.value = null
  value.leave()
}

async function show(options) {
  letGo()
  const turn = ++count
  if (!folder.value || !props.at.path) return
  const { openFile } = await import('./session.js')
  const next = await openFile({ folder: folder.value, path: props.at.path }, options)
  if (turn !== count) return
  if (options?.make && next.status === 'broken') {
    refused.value = { path: next.path, why: fromEngine(next.problem) }
    return remember({ path: '' })
  }
  next.panes++
  session.value = next
}

// The tab remembers it too, because the layout keeps the same object.
const remember = (values) => Object.assign(props.at, values)

function pick(path, make = false) {
  remember({ folder: folder.value, path })
  making = make
  refused.value = null
}

let making = false
watch([folder, () => props.at.path], () => {
  show({ make: making })
  making = false
}, { immediate: true })

/** The folder of the project, once the copy that this design is in was removed. */
const home = computed(() => Object.values(state.cards).find((card) => card.folder === folder.value && card.gone)?.copy_of ?? '')
watch([home, status], async () => {
  const here = session.value
  if (here && !home.value) here.home = null
  if (!home.value || !props.at.path || !['open', 'broken'].includes(status.value)) return
  // Its work came back to the project before, so the tab only goes along. Otherwise only the person can say.
  const same = here.status === 'broken' || (await here.isIn(home.value))
  if (same) remember({ folder: home.value })
  else here.home = { folder: home.value, has: same === false }
}, { immediate: true })

onUnmounted(() => {
  count++
  letGo()
})

async function choose() {
  const picked = await pickFolder()
  if (picked) remember({ folder: picked })
}
</script>

<template>
  <OpenDesign v-if="status === 'open'" :key="session.key" :session="session" :at="at" @another="remember({ path: '' })" />
  <Pane v-else :title="at.path || t('canvas')" :aria-busy="Boolean(folder && at.path) && status === 'loading'">
    <template v-if="folder" #title>
      <FilePath v-if="at.path" :folder="folder" :path="at.path" />
      <Place v-else :folder="folder" />
    </template>
    <template v-if="at.path && !['missing', 'loading'].includes(status)" #buttons>
      <Button kind="quiet" :icon="FolderOpen" :label="t('another')" @click="remember({ path: '' })" />
    </template>
    <Empty v-if="!folder" :icon="FolderOpen" :title="t('noFolder')" :text="t('noFolderText')">
      <Button kind="primary" @click="choose">{{ t('pickFolder') }}</Button>
    </Empty>
    <Start v-else-if="!at.path" :folder="folder" :refused="refused" @pick="pick" />
    <Empty v-else-if="status === 'missing'" :icon="FileQuestionMark" :title="t('missingTitle', { path: at.path })" :text="t('missingText')">
      <Button @click="remember({ path: '' })">{{ t('another') }}</Button>
      <Button kind="primary" @click="show({ make: true })">{{ t('make') }}</Button>
    </Empty>
    <Empty v-else-if="status === 'elsewhere'" :icon="CircleArrowOutUpRight" :title="t('elsewhereTitle')" :text="t('elsewhereText')">
      <Button kind="primary" @click="show({ force: true })">{{ t('openHere') }}</Button>
    </Empty>
    <Empty v-else-if="status === 'broken'" :icon="OctagonX" :title="t('brokenTitle')" :text="t('brokenText', { why: fromEngine(session.problem) })">
      <Button kind="primary" @click="show()">{{ t('tryAgain') }}</Button>
    </Empty>
    <p v-else class="muted wait" role="status">{{ t('opening') }}</p>
  </Pane>
</template>

<style scoped>
.wait {
  padding: var(--space-24);
  text-align: center;
}
</style>
