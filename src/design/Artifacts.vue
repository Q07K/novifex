<script setup>
import { Copy, Ellipsis, FolderDown, GitCompare, LayoutTemplate, Shapes, Plus, X } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import Pick from '../chat/Pick.vue'
import { ask, on } from '../engine.js'
import { open } from '../layout/layout.js'
import { unsavedWhile } from '../layout/unsaved.js'
import { attempt, notice, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import Compare from './Compare.vue'
import { edits, textOf, withChange } from './edits.js'
import Gallery from './Gallery.vue'
import { canChange, canShow, toPage } from './page.js'
import SaveInto from './SaveInto.vue'
import Source from './Source.vue'
import { lineOf } from './source.js'
import { t } from './texts.js'
import Unsaved from './Unsaved.vue'
import { versionsOf } from './versions.js'
import Viewer from './Viewer.vue'

const props = defineProps({ at: { type: Object, required: true } })
const chat = props.at.chat
const card = computed(() => state.cards[chat])
const folder = computed(() => card.value?.folder ?? '')

const cards = ref(null)
/** Names of results that changed while another one is open here. They are offered, and take nothing away. */
const fresh = ref([])
const error = ref('')
const name = ref(props.at.name ?? '')
/** Asked for from outside. It may come only later, when the agent is still writing it. */
let awaited = name.value
/** The version a person chose, or null to follow the newest. */
const pinned = ref(null)
const shown = shallowRef(null)
/** {name, text} of what the preview shows, or null. */
const page = shallowRef(null)
const tab = ref('preview')
const busy = ref(false)
const comparing = ref(false)
const saving = ref(false)
const gallery = ref(false)
const system = ref(true)
const source = useTemplateRef('source')
const viewer = useTemplateRef('viewer')

const key = computed(() => `${chat}/${name.value}`)
const mine = computed(() => edits[key.value])
const newest = computed(() => cards.value?.find((c) => c.name === name.value)?.versions ?? 0)
const last = computed(() => shown.value?.history.at(-1)?.version ?? 0)
const isOld = computed(() => shown.value && shown.value.version < last.value)
/** The version on the screen. What is not saved belongs to the one it was made from. */
const version = computed({
  get: () => String(mine.value?.version ?? shown.value.version),
  set: (value) => (pinned.value = Number(value) === last.value ? null : Number(value)),
})
const news = computed(() => fresh.value.map((one) => cards.value.find((c) => c.name === one).title).join(', '))
const versions = computed(() => versionsOf(shown.value.history).map((one) => ({ ...one, disabled: Boolean(mine.value) && one.value !== version.value })))

let turn = 0
async function read() {
  const now = ++turn
  try {
    const list = await ask('design', 'artifacts', { chat })
    if (now !== turn) return
    const has = (wanted) => list.some((c) => c.name === wanted)
    if (has(awaited)) {
      name.value = awaited
      awaited = ''
    } else if (!has(name.value)) name.value = list[0]?.name ?? ''
    if (!list.length) {
      const tokens = await ask('design', 'tokens', { folder: folder.value }).catch(() => ({ design: true }))
      system.value = tokens.design || tokens.colors.length > 0
      cards.value = []
      return
    }
    const next = await ask('design', 'artifact', { chat, name: name.value, version: pinned.value })
    if (now !== turn) return
    if (!canShow(next.card.kind)) {
      tab.value = 'source'
      page.value = null
    }
    shown.value = next
    const before = new Map(cards.value?.map((c) => [c.name, c.versions]))
    if (cards.value) fresh.value = list.map((c) => c.name).filter((one, n) => one !== name.value && (fresh.value.includes(one) || list[n].versions > (before.get(one) ?? 0)))
    cards.value = list
    error.value = ''
  } catch (failed) {
    if (now === turn) error.value = failed.message
  }
}
watch([name, pinned], read)
// The place is a new object each time something is opened here, also when it names the same result again.
watch(() => props.at, ({ name }) => name && choose(name))
function choose(wanted) {
  awaited = cards.value?.some((c) => c.name === wanted) ? '' : wanted
  if (wanted === name.value) return
  comparing.value = false
  pinned.value = null
  tab.value = 'preview'
  name.value = wanted
}

// A new version can come with any answer of a tool, and from another window.
let timer
const soon = (event) => {
  if (event.chat !== chat || (event.item && !event.item.what.answered)) return
  clearTimeout(timer)
  timer = setTimeout(read, 150)
}
const stop = [on('chat.item', soon), on('changed', soon)]
onMounted(read)
onBeforeUnmount(() => {
  clearTimeout(timer)
  stop.forEach((end) => end())
})

// All that is not saved, written into the source or made by pointing, is one draft and becomes one version.
const base = computed(() => mine.value?.base ?? shown.value?.text ?? '')
const changes = computed(() => mine.value?.changes ?? [])
function keep(base, changes) {
  const { version, from } = mine.value ?? { version: shown.value.version, from: shown.value.text }
  if (base === from && !changes.length) delete edits[key.value]
  else edits[key.value] = { version, from, base, changes }
}
const text = computed({
  get: () => (mine.value ? textOf(mine.value) : shown.value.text),
  set: (value) => keep(value, []),
})
unsavedWhile(() => Object.keys(edits).some((one) => one.startsWith(`${chat}/`)))

// While someone writes in the source, the page waits until they look at it again.
watch([shown, base, tab], async ([now, text]) => {
  if (now?.card.name !== name.value || tab.value !== 'preview' || !canShow(now.card.kind)) return
  const made = await toPage(now.card.kind, text)
  if (now === shown.value && text === base.value) page.value = { name: now.card.name, text: made }
})

async function save(value) {
  busy.value = true
  await attempt(async () => {
    await ask('design', 'save_artifact', { chat, name: name.value, text: value })
    delete edits[key.value]
    if (pinned.value) pinned.value = null
    else await read()
  })
  busy.value = false
}
/** What the page shows of a change only goes away when it loads again. */
async function takeBack(n) {
  keep(base.value, changes.value.toSpliced(n, 1))
  await nextTick()
  viewer.value?.again()
}
async function discard() {
  const again = changes.value.length > 0
  delete edits[key.value]
  await nextTick()
  if (again) viewer.value?.again()
}

async function goTo(line) {
  tab.value = 'source'
  await nextTick()
  source.value?.goTo(line)
}

// An address for the model, in the words of its own tools.
const from = (mark = -1) => [`artifact ${name.value}`, `version ${mine.value?.version ?? shown.value.version}`, mark >= 0 && `line ${lineOf(base.value, mark)}`].filter(Boolean).join(', ')

const more = computed(() => [
  { label: t('copy'), icon: Copy, disabled: !shown.value, run: () => attempt(() => navigator.clipboard.writeText(text.value).then(() => notice(t('copied'), 'done'))) },
  { label: t('export'), icon: FolderDown, disabled: !shown.value, run: () => (saving.value = true) },
  { label: comparing.value ? t('endCompare') : t('compare'), icon: GitCompare, disabled: last.value < 2, run: () => (comparing.value = !comparing.value) },
  null,
  { label: t('templates'), icon: LayoutTemplate, disabled: !folder.value, run: () => (gallery.value = true) },
])
/** In a narrow pane, these are in the same menu. */
const ways = computed(() => (shown.value && !comparing.value && canShow(shown.value.card.kind) ? [...['preview', 'source'].map((one) => ({ label: t(one), checked: tab.value === one, run: () => (tab.value = one) })), null] : []))
function saved(path) {
  saving.value = false
  notice(t('exported', { path }), 'done')
}
const works = computed(() => card.value?.state === 'working')
</script>

<template>
  <Pane class="results" :title="shown?.card.title ?? t('results')" fixed>
    <template #title>
      <Shapes :size="16" aria-hidden="true" />
      <Pick v-if="cards?.length > 1" class="choose" :model-value="name" :label="t('choose')" :options="cards.map((c) => ({ value: c.name, label: c.title }))" @update:model-value="choose" />
      <span v-else-if="shown" class="main clip" :title="shown.card.title">{{ shown.card.title }}</span>
      <span v-if="card" class="more clip" :title="card.title">{{ card.title }}</span>
    </template>
    <template #buttons>
      <Badge v-if="works" tone="info" class="works">{{ t('working') }}</Badge>
      <template v-if="shown && !comparing">
        <Pick v-model="version" edge :label="t('versions')" :options="versions"><template v-if="mine" #default>{{ t('versionWaits') }}</template></Pick>
        <div v-if="canShow(shown.card.kind)" class="tabs wide" role="group" :aria-label="t('results')">
          <Button v-for="one in ['preview', 'source']" :key="one" kind="quiet" class="toggle" :aria-pressed="tab === one" @click="tab = one">{{ t(one) }}</Button>
        </div>
      </template>
      <span class="wide"><Menu :label="t('more')" :icon="Ellipsis" :items="more" /></span>
      <span class="narrow"><Menu :label="t('more')" :icon="Ellipsis" :items="[...ways, ...more]" /></span>
    </template>

    <div v-if="error && !shown" class="middle"><Banner tone="danger" :text="error"><Button size="small" @click="read">{{ t('again') }}</Button></Banner></div>
    <p v-else-if="cards === null" class="middle muted" role="status">{{ t('loading') }}</p>
    <div v-else-if="!cards.length" class="nothing">
      <Empty :icon="Shapes" :title="card?.with?.includes('design') || !card ? t('empty') : t('noTools')" :text="card?.with?.includes('design') || !card ? t('emptyText') : t('noToolsText')">
        <Button v-if="card && !card.with?.includes('design')" :icon="Plus" @click="open({ pane: 'new', folder })">{{ t('newChat') }}</Button>
      </Empty>
      <section v-if="!system" class="start">
        <h2>{{ t('noSystem') }}</h2>
        <p class="muted">{{ t('noSystemText') }}</p>
        <Gallery :folder="folder" :chat="chat" />
      </section>
    </div>
    <Compare v-else-if="comparing && shown" :key="key" :chat="chat" :name="name" :kind="shown.card.kind" :history="shown.history" @close="comparing = false" />
    <div v-else-if="shown" class="shown">
      <div class="notes">
        <Banner v-if="error" tone="danger" :text="error"><Button size="small" @click="read">{{ t('again') }}</Button></Banner>
        <Banner v-if="fresh.length" :text="t('fresh', { titles: news })">
          <Button size="small" @click="choose(fresh[0])">{{ t('show') }}</Button>
          <Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="fresh = []" />
        </Banner>
        <Banner v-if="mine && mine.version < last" tone="warning" :text="t('newer', { n: last })"><Button size="small" @click="discard">{{ t('showIt') }}</Button></Banner>
        <Banner v-else-if="isOld && !mine" :text="t('old', { n: shown.version, all: last })">
          <Button size="small" :busy="busy" @click="save(shown.text)">{{ t('restore') }}</Button>
          <Button size="small" @click="pinned = null">{{ t('newest') }}</Button>
        </Banner>
      </div>
      <div class="main">
        <Viewer v-show="tab === 'preview'" v-if="page" ref="viewer" :key="page.name" :name="`${chat} ${page.name}`" :page="page.text" :title="shown.card.title" :source="base" :findings="shown.findings" :checked="canChange(shown.card.kind)" :from="from" :chat="chat" :folder="folder" :changes="changes" :next="canChange(shown.card.kind) ? last + 1 : 0" @change="keep(base, withChange(base, changes, $event))" @line="goTo" />
        <div v-if="tab === 'source'" class="paper"><Source ref="source" v-model="text" :label="t('source')" @save="mine && save(text)" /></div>
      </div>
      <Unsaved v-if="mine" :changes="changes" :next="last + 1" :busy="busy" @back="takeBack" @discard="discard" @save="save(text)" />
    </div>

    <SaveInto v-if="saving" :chat="chat" :folder="folder" :name="name" :kind="shown.card.kind" :version="shown.version" @close="saving = false" @saved="saved" />
    <Dialog v-if="gallery" wide :title="t('templates')" @close="gallery = false"><Gallery :folder="folder" :chat="chat" @told="gallery = false" /></Dialog>
  </Pane>
</template>

<style scoped>
.results {
  container-type: inline-size;
}

/* It stands where the name of the only result would. */
.results :deep(.choose) {
  margin-inline: calc(-1 * var(--space-8));
  color: inherit;
  font-weight: var(--weight-medium);
}

.tabs {
  display: flex;
  gap: var(--space-4);
}

.toggle[aria-pressed='true'] {
  background: var(--tint-picked);
  font-weight: var(--weight-semibold);
}

/* In a narrow pane, the chat is cut first, and the two ways to look at a result are in the menu. */
@container (max-width: 640px) {
  .works {
    display: none;
  }
}

@container (min-width: 441px) {
  .narrow {
    display: none;
  }
}

@container (max-width: 440px) {
  .wide {
    display: none;
  }
}

.middle {
  padding: var(--space-16);
}

.nothing {
  height: 100%;
  overflow: auto;
}

.start {
  display: grid;
  gap: var(--space-8);
  max-width: 960px;
  margin: 0 auto;
  padding: var(--space-24);
}

.start .gallery {
  margin-top: var(--space-16);
}

.shown {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  height: 100%;
}

.main {
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  min-height: 0;
}

.paper {
  margin: 0 var(--space-16) var(--space-16);
}

.notes > * {
  margin: var(--space-8) var(--space-16);
}
</style>
