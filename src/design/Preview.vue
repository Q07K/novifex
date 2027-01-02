<script setup>
// A page of the project: an HTML or SVG file, with everything it loads from the folder.
import { ArrowLeft, FolderOpen } from '../ui/icons.js'
import { inject, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { ask, on } from '../engine.js'
import Place from '../projects/Place.vue'
import { state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Pane from '../ui/Pane.vue'
import { bring, pageOf, toText } from './bring.js'
import { toPage } from './page.js'
import PickPage from './PickPage.vue'
import { lineOf } from './source.js'
import { t } from './texts.js'
import Viewer from './Viewer.vue'

const props = defineProps({ at: { type: Object, required: true } })

/** {page, source, findings, missing} */
const shown = shallowRef(null)
const error = ref('')
const viewer = useTemplateRef('viewer')
/** The pages before this one, for the way back. */
const trail = ref([])

/** The tab remembers it too, because the layout keeps the same object. */
function go(path) {
  trail.value.push(props.at.path)
  Object.assign(props.at, { path })
}
function back() {
  Object.assign(props.at, { path: trail.value.pop() })
}

/** The place in the next page that a link names. */
let place = ''
/** Whether the preview goes there itself. The page is still locked away: it says where a link leads, and the engine
    gives only files of the folder. Without a person who just clicked, a script of the page asked for it. */
function followed(link) {
  const next = navigator.userActivation.isActive && pageOf(props.at.path, link)
  if (!next) return false
  if (next.path === props.at.path) viewer.value.tell({ show: next.id })
  else {
    place = next.id
    go(next.path)
  }
  return true
}
function hear(message) {
  if (message.focused || message.again) soon()
  if (!message.loaded || !place) return
  viewer.value.tell({ show: place })
  place = ''
}

let turn = 0
async function read() {
  const now = ++turn
  const { folder, path } = props.at
  if (!path) return
  try {
    const file = (one) => ask('design', 'read_file', { folder, path: one }).then(({ base64 }) => base64)
    const source = toText(await file(path))
    const findings = await ask('design', 'check', { folder, path }).catch(() => [])
    const kind = /\.svg$/i.test(path) ? 'svg' : 'html'
    // Marks first, so that they count the tags of the file and not of what is put in.
    const { page, missing } = await bring(await toPage(kind, source), path, file)
    if (now !== turn) return
    // The same text again would start the page anew for nothing.
    if (page !== shown.value?.page || findings.length !== shown.value.findings.length) shown.value = { page, source, findings, missing }
    error.value = ''
  } catch (failed) {
    if (now === turn) error.value = failed.message
  }
}

// Any program can change the files. Those of our own chats say so, for others we look when the person comes back.
const tab = inject('tab')
let timer
function soon() {
  clearTimeout(timer)
  if (tab.shown) timer = setTimeout(read, 200)
}
const heard = (event) => {
  if (event.chat !== props.at.chat && state.cards[event.chat]?.folder !== props.at.folder) return
  if (!event.item || event.item.what.answered) soon()
}
const stop = [on('chat.item', heard), on('changed', heard)]
watch(() => tab.shown, soon)
onMounted(() => {
  window.addEventListener('focus', soon)
  read()
})
watch(() => [props.at.folder, props.at.path], () => {
  shown.value = null
  read()
})
onBeforeUnmount(() => {
  window.removeEventListener('focus', soon)
  clearTimeout(timer)
  stop.forEach((end) => end())
})

const from = (mark = -1) => (mark >= 0 ? `${props.at.path}:${lineOf(shown.value.source, mark)}` : props.at.path)
</script>

<template>
  <Pane :title="at.path || t('preview')" fixed>
    <template #title>
      <Place :folder="at.folder" />
      <!-- The tab has only the name of the file. -->
      <span v-if="at.path?.includes('/')" class="path clip caption muted" :title="at.path">{{ at.path }}</span>
    </template>
    <template #buttons>
      <Button v-if="trail.length" kind="quiet" :icon="ArrowLeft" :label="t('back')" @click="back" />
      <Button v-if="at.path" kind="quiet" :icon="FolderOpen" :label="t('otherPage')" @click="go('')" />
    </template>
    <PickPage v-if="!at.path" :folder="at.folder" @pick="go" />
    <div v-else-if="error && !shown" class="note"><Banner tone="danger" :text="error"><Button size="small" @click="read">{{ t('again') }}</Button></Banner></div>
    <p v-else-if="!shown" class="note muted" role="status">{{ t('loading') }}</p>
    <div v-else class="shown">
      <div class="notes">
        <Banner v-if="error" tone="danger" :text="error"><Button size="small" @click="read">{{ t('again') }}</Button></Banner>
        <Banner v-if="shown.missing.length" tone="warning" :text="t('missing', { files: shown.missing.slice(0, 5).join(', ') })" />
      </div>
      <Viewer ref="viewer" :name="at.path" :go="followed" @said="hear" :page="shown.page" :title="at.path" :source="shown.source" :findings="shown.findings" checked :from="from" :chat="at.chat" :folder="at.folder" />
    </div>
  </Pane>
</template>

<style scoped>
.path {
  flex: none;
  max-width: 50%;
}

.note {
  padding: var(--space-16);
}

.notes > * {
  margin: var(--space-8) var(--space-16);
}

.shown {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  height: 100%;
}
</style>
