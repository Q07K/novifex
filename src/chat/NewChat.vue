<script setup>
// The start of a chat: a folder, a message, and what may be changed about how the work is done.
import { CloudUpload, FolderPlus, Server, ServerOff, TriangleAlert } from '../ui/icons.js'
import { computed, inject, onBeforeUnmount, onMounted, reactive, ref, useTemplateRef, watch } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { pickFolder } from '../host.js'
import { copyOf, serveBox, went } from '../comments/sent.js'
import { isFree } from '../layout/keyboard.js'
import { aroundOf, toolsFor } from '../layout/around.js'
import { hasCanvas, open } from '../layout/layout.js'
import { short } from '../models/address.js'
import { seen, trouble } from '../models/check.js'
import { look } from '../models/choices.js'
import Connect from '../models/Connect.vue'
import { say } from '../models/findings.js'
import { usedWindow } from '../models/values.js'
import { draftOf } from '../pieces.js'
import { iconOf } from '../projects/icons.js'
import { projectAt, projects } from '../projects/projects.js'
import { EXTRAS, keyOf } from '../projects/rules.js'
import { whenBack } from '../review/again.js'
import { attempt, readSettings, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Logo from '../ui/Logo.vue'
import Pane from '../ui/Pane.vue'
import { language } from '../words.js'
import { isOutside } from '../models/address.js'
import { joined, modelsWith, modes } from './choices.js'
import Mark from '../ui/Mark.vue'
import Level from './Level.vue'
import { canChoose } from './levels.js'
import MessageBox from './MessageBox.vue'
import { othersIn } from './others.js'
import Pick from './Pick.vue'
import { namesOf } from './pictures.js'
import { linesOf, withBeside } from './beside.js'
import { textOf } from './said.js'
import { offered, standOf } from './start.js'
import { isInWork } from './status.js'
import { extrasIn, t } from './texts.js'

const props = defineProps({ at: { type: Object, required: true } })
const draft = draftOf('new')

// An outside server gets what is said and read, so the line about the own computer must not be shown then.
const outsideHost = computed(() => {
  const server = model.value ? JSON.parse(model.value)[0] : ''
  return isOutside(server) ? new URL(server).host : ''
})

// Project
const ANOTHER = '\0another'
const added = ref([])
const recent = computed(() => offered([...added.value, props.at.folder].filter(Boolean), projects.value.values()))
// The tab remembers it, so it stays the same whatever other chats do in the meantime, also after a restart. Its colour comes from it, too.
const stay = (path) => Object.assign(props.at, { folder: path })
const folder = computed({ get: () => props.at.folder ?? '', set: (path) => (path === ANOTHER ? another() : stay(path)) })
watch(() => props.at.folder || recent.value[0], (path) => path && path !== props.at.folder && stay(path), { immediate: true })
/** A chat that works in a copy can lead here, and then the new one works in that copy, too. */
function nameOf(path) {
  const { key, name } = projectAt(path)
  return key === keyOf(path) ? name : t('inCopy', { folder: name })
}
const folders = computed(() => [
  ...recent.value.map((path) => ({ value: path, label: nameOf(path), about: path, icon: iconOf(projectAt(path).icon) })),
  { value: ANOTHER, label: t('otherFolder'), icon: FolderPlus },
])
const another = () => attempt(async () => {
  const path = await pickFolder()
  if (!path) return
  added.value.unshift(path)
  stay(path)
})

// Who works, and how
const guests = ref([])
onMounted(() => ask('chat', 'guests').then((found) => (guests.value = found), () => {}))
const guest = ref('')
const workers = computed(() => [
  { value: '', label: t('ours'), about: outsideHost.value ? t('oursOutside', { host: outsideHost.value }) : t('oursAbout'), icon: Mark },
  ...guests.value.map((g) => ({ value: g.id, label: [g.title, g.version].filter(Boolean).join(' '), about: fromEngine(g.problem) ?? t('guestAbout'), icon: CloudUpload, disabled: Boolean(g.problem) })),
])
/** What the settings say for this folder. */
const usual = ref(state.settings.values)
/** What is wrong with the settings that the project brings. */
const problems = ref([])
watch([folder, () => state.settings], async ([path, mine]) => {
  const own = path && (await ask('settings', 'read', { folder: path }).catch(() => null))
  if (path !== folder.value) return
  usual.value = own?.values ?? mine.values
  problems.value = (own?.problems ?? []).filter((problem) => !mine.problems.includes(problem))
}, { immediate: true })
const servers = computed(() => usual.value.servers ?? [])
/** What the person picked here, or ''. */
const picked = reactive({ mode: '', model: '' })
const mode = computed({ get: () => picked.mode || usual.value.mode || 'ask', set: (value) => (picked.mode = value) })
const usualModel = computed(() => {
  const { server, model } = usual.value.roles?.chat ?? {}
  return model ? [server, model] : [servers.value[0]?.address ?? '', servers.value[0]?.model ?? '']
})
const model = computed({ get: () => picked.model || joined(...usualModel.value), set: (value) => (picked.model = value) })
const models = computed(() => modelsWith(JSON.parse(model.value)))
/** How much the model thinks, or '' for what its server does. */
const level = ref('')
const hasLevels = computed(() => {
  const [address, name] = JSON.parse(model.value)
  const server = servers.value.find((server) => server.address === address)
  return !guest.value && Boolean(server) && canChoose(seen[address], name, server.model)
})
/** How the project of the folder begins its chats. */
const begins = computed(() => (folder.value ? projectAt(folder.value).start : {}))
/** The person chose the worktree when asked about the others at work. */
const asked = ref(false)
/** Why there can be no worktree of the folder, and the files that it would not have. */
const copy = ref({ why: '', left: [] })
const worktree = computed(() => (Boolean(begins.value.worktree) || asked.value) && !copy.value.why)
async function lookAtCopy() {
  const path = folder.value
  const found = path && (await ask('work', 'can_copy', { folder: path }).then((left) => ({ why: '', left }), (error) => ({ why: error.message, left: [] })))
  if (path !== folder.value) return
  copy.value = found || { why: t('folderMissing'), left: [] }
}
watch(folder, () => {
  copy.value = { why: '', left: [] }
  asked.value = false
  lookAtCopy()
}, { immediate: true })
whenBack(lookAtCopy)
const leftOut = computed(() => copy.value.left.length && t('copyLeaves', { files: copy.value.left.slice(0, 5).join(', ') + (copy.value.left.length > 5 ? ` +${copy.value.left.length - 5}` : '') }))
/** From this context on, these tools come with every chat. In less, the tokens they take of every request are missing elsewhere. */
const ROOMY = { canvas: 16_384, browser: 32_768, panes: 32_768 }
/** The context of the model, or Infinity if nobody knows it. */
const room = computed(() => {
  const [address, name] = JSON.parse(model.value)
  const server = servers.value.find((server) => server.address === address) ?? {}
  // The server was asked about its saved model. Of others, and of a model that is not loaded yet, nobody knows the size.
  const found = name === (server.model ?? '') ? seen[address]?.report?.window : null
  return server.window || found ? usedWindow(server.window, found) : Infinity
})
/** For the bar: who will work, and whether they can. */
const program = computed(() => {
  const other = workers.value.find(({ value }) => value && value === guest.value)
  if (other) return { icon: CloudUpload, name: other.label, stand: t('leaves') }
  if (!servers.value.length) return { icon: ServerOff, name: t('server'), stand: t('serverMissing') }
  const [address] = JSON.parse(model.value)
  const said = seen[address]
  const problem = said?.report && trouble(said.report)
  return { icon: problem ? ServerOff : Server, name: short(address), stand: t(standOf(said, problem)), problem, why: problem && say(problem, language.value).text }
})
watch(() => state.settings.values.servers, () => look(), { immediate: true })
// Whoever starts the server in another window comes back to this one.
whenBack(() => look(Boolean(program.value.problem)))
/** What the person asks for decides whether it becomes a design or code, and whether a page opens in the app. */
const extras = computed(() => ({ ...EXTRAS, ...begins.value.extras }))
const isOn = (name) => extras.value[name] ?? room.value >= ROOMY[name]
const picks = computed(() => Object.keys(EXTRAS).filter(isOn))
/** What the skill in the message needs beyond that. */
const needs = ref([])
/** A canvas that is open is for the chat, too, but not for one that works in a copy. A layer in the message always needs it. */
const draws = computed(() => (hasCanvas(folder.value) && !worktree.value) || draft.pieces.some(({ kind }) => kind === 'layer'))
const around = computed(() => aroundOf('', folder.value))
const comes = computed(() => [...needs.value, ...toolsFor(around.value), ...(draws.value ? ['canvas'] : [])])
const wanted = computed(() => [...new Set([...picks.value, ...comes.value])])
/** Making the separate copy takes some seconds. */
const copying = ref(false)
const tab = inject('tab')
let begun = ''
/** What the person must know about the worktree that the project asks for, before the message is sent. */
const notice = computed(() => {
  if (copying.value) return { tone: 'info', text: t('copying') }
  if (begins.value.worktree && copy.value.why) return { tone: 'warning', text: `${copy.value.why} ${t('noCopy')}` }
  return worktree.value && leftOut.value ? { tone: 'info', text: leftOut.value } : null
})

/** While others work in the folder: {others, answer}. */
const question = ref(null)
/** Returns false if the person does not want to start now. */
async function mayStart() {
  const others = worktree.value || mode.value === 'look' ? [] : othersIn(folder.value, Object.values(state.cards).filter(isInWork))
  if (!others.length) return true
  const how = await new Promise((answer) => (question.value = { others, answer }))
  question.value = null
  asked.value = how === 'copy'
  return Boolean(how)
}

async function start(message) {
  if (!folder.value) throw Error(t('folderMissing'))
  // Without a text, the message stays and no reason is shown.
  if (!(await mayStart())) throw Error('')
  const [server, name] = JSON.parse(model.value)
  const pieces = copyOf(message.pieces)
  const text = textOf({ text: message.text, pieces })
  const values = { folder: folder.value, text: guest.value ? text : withBeside(text, linesOf(around.value), []), pictures: namesOf(pieces), mode: mode.value, worktree: worktree.value }
  const ours = { server, model: name || undefined, effort: (hasLevels.value && level.value) || undefined, with: wanted.value }
  copying.value = worktree.value
  try {
    begun = (await ask('chat', 'start', { ...values, ...(guest.value ? { guest: guest.value } : ours) })).chat
    went(begun, pieces)
  } finally {
    copying.value = false
  }
}
const box = useTemplateRef('box')
onBeforeUnmount(serveBox('new', () => box.value?.send()))
/** Whoever has gone on to something else in the meantime is not interrupted. */
function show() {
  const isHere = isFree() || document.getElementById(`view-${tab.id}`)?.contains(document.activeElement)
  open({ pane: 'chat', chat: begun }, { where: isHere ? 'here' : 'side' })
  // The choices were for that chat. The next one begins with the usual ones, only in the same folder.
  Object.assign(picked, { mode: '', model: '' })
  guest.value = ''
  level.value = ''
  asked.value = false
}
</script>

<template>
  <Pane :title="t('newChat')" fixed>
    <template #title>
      <component :is="program.icon" :size="16" aria-hidden="true" />
      <span class="main clip" :title="program.name">{{ program.name }}</span>
      <span class="more clip" :title="program.why ?? program.stand">{{ program.stand }}</span>
    </template>
    <div v-if="!servers.length && !guest" class="first">
      <Connect @done="attempt(readSettings)"><Logo /></Connect>
      <div class="instead">
        <Button v-for="g in guests.filter((g) => !g.problem)" :key="g.id" kind="quiet" :icon="CloudUpload" @click="guest = g.id">{{ t('useGuest', { name: g.title }) }}</Button>
      </div>
    </div>
    <!-- Where and who work stand under the message, beside how. The worktree and the extra tools are set for the project. -->
    <div v-else class="new">
      <div class="part upper">
        <div class="head">
          <Logo />
          <h1>{{ t('newTitle') }}</h1>
        </div>
      </div>
      <div v-if="problems.length || mode === 'all' || guest || notice" class="part notes"><div class="column">
        <Banner v-if="notice" :tone="notice.tone" :text="notice.text" />
        <Banner v-for="problem in problems" :key="problem" tone="warning" :text="fromEngine(problem)" />
        <Banner v-if="mode === 'all'" tone="warning" :text="guest === 'claude' ? `${t('allWarning')} ${t('allFolder')}` : t('allWarning')" />
        <Banner v-if="guest" tone="warning" :text="t('guestLeaves')" />
      </div></div>
      <div class="part lower"><div class="column">
        <MessageBox ref="box" v-model:needs="needs" data-keyboard flies="new" :draft="draft" :submit="start" @sent="show" :folder="folder" :guest="guest" :tools="guest ? null : picks" :choices="[guest, mode, model, worktree].join()" :model="guest ? null : JSON.parse(model)" :send-label="t('start')">
          <template #tools>
            <Button v-if="!recent.length" kind="quiet" :icon="FolderPlus" @click="another">{{ t('noFolder') }}</Button>
            <Pick v-else v-model="folder" :label="t('project')" :options="folders" :empty="t('noFolder')" :icon="iconOf(projectAt(folder).icon)" />
            <Pick v-model="mode" :label="t('mode')" :options="modes" />
            <span class="where">
              <Pick v-model="guest" :label="t('worker')" :options="workers" />
              <Pick v-if="!guest" v-model="model" :label="t('model')" :options="models" :empty="t('noModel')" @open="look" />
              <Level v-if="hasLevels" v-model="level" />
            </span>
          </template>
        </MessageBox>
      </div></div>
    </div>
    <Dialog v-if="question" :title="t('othersWork')" @close="question.answer('')">
      <ul><li v-for="card in question.others" :key="card.id">{{ card.title }}</li></ul>
      <p>{{ t('othersWorkAbout') }}</p>
      <p v-if="copy.why || leftOut" class="caption left">{{ copy.why || leftOut }}</p>
      <template #actions>
        <Button @click="question.answer('')">{{ t('cancel') }}</Button>
        <Button @click="question.answer('here')">{{ t('startAnyway') }}</Button>
        <Button kind="primary" :disabled="Boolean(copy.why)" @click="question.answer('copy')">{{ t('startInCopy') }}</Button>
      </template>
    </Dialog>
  </Pane>
</template>

<style scoped>
/* No chat can start yet. */
.first {
  height: 100%;
  overflow: auto;
}

.instead {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  padding-bottom: var(--space-24);
}

.new {
  display: grid;
  grid-template-areas: 'upper' 'notes' 'lower';
  grid-template-rows: minmax(var(--space-64), 1fr) minmax(0, auto) minmax(0, auto);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  container-type: inline-size;
}

/* With the room at the sides and the width of a chat, so that the message box stays where it is when the chat begins. */
.part {
  overflow-y: scroll;
  padding-left: var(--space-12);
}

.column {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  width: 100%;
  max-width: 720px;
  margin: 0 auto;
  padding: 0 var(--space-24);
}

.upper {
  display: grid;
  grid-area: upper;
  grid-template-rows: 1fr auto;
}

.head {
  display: grid;
  gap: var(--space-8);
  place-content: center;
  justify-items: center;
  padding: var(--space-24);
  text-align: center;
}

.options {
  gap: var(--space-12);
  padding-block: var(--space-16) var(--space-12);
}

.notes {
  grid-area: notes;
}

.notes > .column {
  padding-bottom: var(--space-4);
}

.picks {
  grid-area: picks;
}

.picks > .column {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  padding-block: var(--space-4);
}

.project {
  display: flex;
  flex: 1 0 40%;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

.project > :deep(.edge) {
  flex: none;
  max-width: 60%;
}

.label {
  flex: none;
}

.where {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-width: 0;
  margin-inline-start: auto;
}

.lower {
  grid-area: lower;
}

.lower > .column {
  padding-block: var(--space-4) var(--space-16);
}

/* The mark says which program; its name is still in the button for whoever asks. */
@container (width <= 520px) {
  .where > :deep(.pick:first-child .clip) {
    display: none;
  }
}

/* Both are also in the list that opens, and the name of the button says what it is for. */
@container (width < 480px) {
  .path,
  .label {
    display: none;
  }

  .project > :deep(.edge) {
    max-width: 100%;
  }
}

.label,
summary {
  font-weight: var(--weight-medium);
}

.under {
  padding-inline-start: var(--space-24);
}

.left {
  overflow-wrap: anywhere;
}

.left > svg {
  color: var(--color-warning);
}

.under > svg {
  margin-inline-end: var(--space-4);
  vertical-align: text-bottom;
}

.turning {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}

details > div {
  margin-top: var(--space-8);
}

summary {
  min-height: var(--control-small);
  border-radius: var(--radius-4);
}
</style>
