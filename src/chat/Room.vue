<script setup>
// An open chat: its messages, what it waits for, and the box to write in.
import { Bot, CircleArrowOutUpRight, CirclePause, CircleStop, CloudUpload, Cpu, FileDiff, GitFork, MessageCircleQuestionMark, MessagesSquare, OctagonX, Shapes, TriangleAlert, X } from '../ui/icons.js'
import { computed, inject, nextTick, onBeforeUnmount, onMounted, provide, reactive, ref, useTemplateRef, watch } from 'vue'
import { ask, on } from '../engine.js'
import { backIn, copyOf, serveBox, went } from '../comments/sent.js'
import { hasCanvas, isRead, isSeen, offer, open, openAside } from '../layout/layout.js'
import { boxOf } from '../layout/same.js'
import { aroundOf, toolsFor } from '../layout/around.js'
import { seen } from '../models/check.js'
import { look } from '../models/choices.js'
import { addPiece, draftOf } from '../pieces.js'
import Place from '../projects/Place.vue'
import { projectAt } from '../projects/projects.js'
import { attempt, hold, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { anew } from './anew.js'
import Approval from './Approval.vue'
import { hasLostServer, joined, modelsWith, modes } from './choices.js'
import { commandIn, oldCommandIn } from './commands.js'
import GoOn from './GoOn.vue'
import HandOver from './HandOver.vue'
import { taskFor } from './helpers.js'
import Activity from './Activity.vue'
import Level from './Level.vue'
import { canChoose } from './levels.js'
import Meter from './Meter.vue'
import MessageBox from './MessageBox.vue'
import Pick from './Pick.vue'
import { modelOf, namesOf, piecesOf } from './pictures.js'
import { newResult, ownHelpers, ownStart, plainTitle } from './rows.js'
import { linesOf, withBeside, withoutBeside } from './beside.js'
import { fromText, textOf } from './said.js'
import { isWorking } from './status.js'
import { useSum } from './sum.js'
import { countOf, filesIn, sumOf, t } from './texts.js'
import Thread from './Thread.vue'
import Waiting from './Waiting.vue'

const props = defineProps({ view: { type: Object, required: true }, at: { type: Object, default: () => ({}) } })
const { id } = props.view.card
const card = computed(() => props.view.card)
const working = computed(() => isWorking(card.value))
const draft = draftOf(id)
const thread = useTemplateRef('thread')
const box = useTemplateRef('box')
const act = (name, values = {}) => ask('chat', name, { chat: id, ...values })

const badges = {
  asking: ['warning', TriangleAlert, 'asking'],
  failed: ['danger', OctagonX, 'failed'],
  stopped: ['plain', CirclePause, 'stopped'],
  elsewhere: ['plain', CircleArrowOutUpRight, 'elsewhere'],
}
/** That it works is told where it works. */
const badge = computed(() => badges[card.value.state])

// Sending
/** Tools that the skill in the message needs. */
const needs = ref([])
/** They come with the message that needs them. What is open beside the chat is for the model, too, and so is what a piece of the message is from. */
async function giveTools({ pieces }, wanted, around) {
  if (!tools.value || isLookOnly.value) return
  const has = (...kinds) => pieces.some(({ kind }) => kinds.includes(kind))
  const draws = hasCanvas(card.value.folder) || has('layer')
  const all = [...wanted, ...toolsFor(around), ...(has('element') ? ['browser'] : []), ...(has('terminal') ? ['panes'] : []), ...(draws ? ['canvas'] : [])]
  const more = [...new Set(all)].filter((name) => !tools.value.includes(name))
  if (more.length) await act('give', { with: more })
}
/** Gives the chat what it needs for a message, and returns the text for the model. `before` is what the model has seen by then. */
async function prepared({ text, pieces }, wanted, before = props.view.items) {
  const around = aroundOf(id, card.value.folder)
  await giveTools({ pieces }, wanted, around)
  const whole = textOf({ text, pieces })
  // Another program has tools of its own and none for these.
  return tools.value && !isLookOnly.value ? withBeside(whole, linesOf(around), before) : whole
}
async function submit(message, when) {
  const helper = isLookOnly.value ? null : commandIn(message.text)
  if (helper) {
    const pieces = copyOf(message.pieces)
    const { chat } = await act('help', { role: helper.role, text: taskFor(helper.role, { text: helper.task, pieces }), pictures: namesOf(pieces) })
    went(chat, pieces)
    return thread.value?.toEnd()
  }
  const pieces = copyOf(message.pieces)
  await act('send', { text: await prepared({ text: message.text, pieces }, needs.value), pictures: namesOf(pieces), when, seen: props.view.lines })
  went(id, pieces)
  thread.value?.toEnd()
}

function takeBack({ text, pictures }) {
  const old = fromText(text)
  draft.text = [draft.text, old.text].filter((part) => part.trim()).join('\n\n')
  backIn(id, withoutBeside(old.pieces))
  draft.pieces.push(...piecesOf(pictures))
  box.value?.focus()
}

// Stopping. One press of Esc is easily a mistake.
const warned = ref(false)
const stop = () => attempt(() => act('stop'))
function key(event) {
  if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing || !working.value || event.target.closest('[popover], dialog')) return
  if (warned.value) return void stop()
  warned.value = true
  setTimeout(() => (warned.value = false), 2000)
}

// Mode and model
const wantsAll = ref(false)
const mode = computed({
  get: () => props.view.mode,
  set: (value) => (value === 'all' ? (wantsAll.value = true) : attempt(() => act('set_mode', { mode: value }))),
})
function allowAll() {
  wantsAll.value = false
  attempt(() => act('set_mode', { mode: 'all' }))
}
const model = computed({
  get: () => joined(card.value.server, card.value.model),
  set: (value) => {
    const [server, name] = JSON.parse(value)
    attempt(() => act('set_model', { server, model: name }))
  },
})
const level = computed({
  get: () => card.value.effort ?? '',
  set: (value) => attempt(() => act('set_effort', { effort: value || null })),
})
/** Gone as soon as the person turns it off. */
const suggestion = computed(() => (projectAt(card.value.folder).suggest && card.value.state === 'idle' && state.suggestions[id]) || '')
const isLost = computed(() => hasLostServer(card.value))
const models = computed(() => modelsWith(isLost.value ? [] : [card.value.server, card.value.model]).map((option) => ({ ...option, disabled: !JSON.parse(option.value)[1] })))
const tools = computed(() => (card.value.guest ? null : (card.value.with ?? [])))
const isLookOnly = computed(() => ['side', 'agent'].includes(card.value.kind))
const hasLevels = computed(() => {
  const { server, model, guest, effort } = card.value
  if (isLookOnly.value || guest) return false
  return Boolean(effort) || canChoose(seen[server], model, state.settings.values.servers?.find(({ address }) => address === server)?.model)
})
const sum = isLookOnly.value ? ref(null) : useSum(() => card.value)
const changes = computed(() => (sum.value ? sumOf(sum.value) : t('changes')))

// Chats that belong to this one
const children = computed(() => Object.values(state.cards).filter((c) => c.parent === id).sort((a, b) => b.changed - a.changed))
onMounted(() => {
  // Questions of chats that nobody has opened in this window are not known yet.
  for (const child of children.value.filter((c) => c.state === 'asking')) {
    ask('chat', 'open', { chat: child.id }, ({ asks }) => asks.forEach((question) => (state.asks[question.id] = question))).catch(() => {})
  }
})
/** Questions on the side ask in their own tab while that can be seen. */
const asks = computed(() => Object.values(state.asks).filter(({ chat }) => chat === id || (state.cards[chat]?.parent === id && !(state.cards[chat].kind === 'side' && isRead(chat)))))
const related = computed(() => children.value.filter((child) => child.kind !== 'agent').map((child) => ({
  label: `${t(`kind_${child.kind}`)}: ${child.title}`,
  run: () => (child.kind === 'side' ? openAside({ chat: id, side: child.id }) : open({ pane: 'chat', chat: child.id })),
})))

// Handing work over
/** The helpers that the person sent off. They are kept open, because their reports stand in this chat. */
const sent = computed(() => {
  const own = children.value.some((c) => c.kind === 'agent') ? ownHelpers(props.view.items) : []
  return children.value.filter((c) => c.kind === 'agent' && !own.includes(plainTitle(c.title))).map((c) => c.id)
})
const held = new Map()
watch(sent, (ids) => {
  for (const [chat, { release }] of held) if (!ids.includes(chat)) held.delete(chat) && release()
  for (const chat of ids.filter((chat) => !held.has(chat))) {
    held.set(chat, hold(chat))
    // What cannot be read is still in the list of helpers.
    held.get(chat).ready.catch(() => {})
  }
}, { immediate: true })
onBeforeUnmount(() => held.forEach(({ release }) => release()))
const startOf = (items = []) => items[ownStart(items)]?.at
const helpers = computed(() => sent.value.map((chat) => ({ id: chat, at: startOf(state.chats[chat]?.items) })).filter(({ at }) => at).sort((a, b) => a.at - b.at))
/** { text, role, pieces } while the dialog is open. */
const handing = ref(null)
function handOver() {
  const text = oldCommandIn(draft.text) ? draft.text.replace('@', '/') : draft.text
  const { role, task } = commandIn(text) ?? { role: 'explore', task: draft.text }
  handing.value = { role, text: task, pieces: copyOf(draft.pieces) }
}
function handedOver(chat) {
  went(chat, handing.value.pieces)
  handing.value = null
  Object.assign(draft, { text: '', pieces: [] })
  thread.value?.toEnd()
}

/** `now` sends it with all that is in the box. */
function quote(item, now) {
  addPiece(id, item)
  box.value?.focus()
  if (now) box.value?.send()
}
onBeforeUnmount(serveBox(id, () => box.value?.send()))

const isSide = props.view.card.kind === 'side'
const opened = reactive(new Set())
const show = (at) => open(at, { where: 'side' })

// The first result appears next to the chat by itself, if there is room. A new one that nobody sees is offered here, and
// one that comes while another is open beside the chat is offered there.
const tab = inject('tab')
const results = { pane: 'artifacts', chat: id }
/** { name, title } */
const fresh = ref(null)
onBeforeUnmount(on('chat.item', ({ chat, item }) => {
  const made = chat === id && item.what.answered && newResult(props.view.items, item.line)
  if (!made) return
  if (made.first && tab.shown) offer({ ...results, name: made.name }, tab.id)
  if (!isSeen(results)) fresh.value = made
}))
watch(() => isSeen(results), () => (fresh.value = null))

provide('chat', {
  id,
  view: computed(() => props.view),
  opened,
  toggle: (row) => opened.delete(row) || opened.add(row),
  show,
  quote,
  quotesTo: id,
  aside: isSide ? null : (item) => {
    addPiece(boxOf({ pane: 'side', chat: id }), item)
    openAside({ chat: id })
  },
  fork: isLookOnly.value ? null : (line) => attempt(async () => open({ pane: 'chat', chat: (await act('fork', { line })).chat })),
  get tools() {
    return isLookOnly.value ? null : tools.value
  },
  async resend(line, message, files, wanted) {
    const text = await prepared(message, wanted, props.view.items.filter((item) => item.line < line))
    const started = await act('resend', { line, text, pictures: namesOf(message.pieces), files })
    if (started) open({ pane: 'chat', chat: started.chat })
    else thread.value?.toEnd()
  },
})

/** Shows the part that was copied from the other chat, too. */
const earlier = ref(false)
const isCopied = isLookOnly.value && ownStart(props.view.items) > 0
/** Something else on the screen leads to a line of the record. It counts once, not again when the tab comes back. */
async function goToLine() {
  const { line } = props.at
  if (line === undefined) return
  delete props.at.line
  if (thread.value.goTo(line) || !isCopied) return
  earlier.value = true
  await nextTick()
  thread.value.goTo(line)
}
onMounted(goToLine)
watch(() => props.at, goToLine)
</script>

<template>
  <Pane class="chat" :title="card.title" fixed @keydown="key" @dragover="box?.drag($event)" @drop="box?.drop($event)">
    <template #title><Place :folder="card.folder" /></template>
    <template #buttons>
      <Button v-if="card.kind === 'fork' && state.cards[card.parent]" kind="quiet" :icon="GitFork" :label="t('openOrigin')" @click="open({ pane: 'chat', chat: card.parent })" />
      <Activity :chat="id" :todo="view.todo" @report="quote" />
      <Badge v-if="card.guest" tone="warning" :icon="CloudUpload" :title="t('leaves')"><span class="extra">{{ t('leaves') }}</span></Badge>
      <Badge v-if="badge" :tone="badge[0]" :icon="badge[1]" :title="t(badge[2])"><span class="extra">{{ t(badge[2]) }}</span></Badge>
      <Menu v-if="related.length" :label="t('related')" :icon="MessagesSquare" :items="related" />
      <Button v-if="card.with?.includes('design')" kind="quiet" :icon="Shapes" :label="t('results')" @click="show({ pane: 'artifacts', chat: id })" />
      <Button v-if="!isSide" kind="quiet" :icon="MessageCircleQuestionMark" :label="t('aside')" @click="openAside({ chat: id })" />
      <Button v-if="!isLookOnly" class="changes" kind="quiet" :icon="FileDiff" :label="sum ? '' : changes" :aria-label="changes" :title="changes" @click="show({ pane: 'review', chat: id })">
        <span class="sum">{{ filesIn(sum) }}</span>
        <span v-if="sum.added || sum.removed" class="sum lines numbers"><span class="added">+{{ countOf(sum.added) }}</span><span class="removed">−{{ countOf(sum.removed) }}</span></span>
      </Button>
    </template>
    <div class="room">
      <div class="upper">
        <div v-if="isLookOnly" class="strip">
          <span class="muted">{{ t('lookOnly') }}</span>
          <Button v-if="isCopied && !earlier" size="small" @click="earlier = true">{{ t('earlier') }}</Button>
          <Button size="small" @click="open({ pane: 'chat', chat: card.parent })">{{ t('openParent') }}</Button>
        </div>
        <Thread ref="thread" :key="String(earlier)" class="thread" :own="isCopied && !earlier" :view="view" :working="working" :helpers="helpers" @continue="(hide) => attempt(() => act('continue', { hide }))" />
        <!-- It lies over the talk, so that nothing moves for the moment it is there. -->
        <p class="hint caption" role="status"><span v-if="warned && working">{{ t('stopAgain') }}</span></p>
      </div>
      <div class="lower"><div class="dock">
        <Banner v-if="card.state === 'elsewhere'" tone="info" :text="t('elsewhereAbout')" />
        <Banner v-if="isLost && !card.gone && card.kind !== 'test'" tone="warning" :text="t('serverGone')">
          <Pick v-if="models.length" v-model="model" edge :label="t('model')" :options="models" :empty="t('chooseModel')" @open="look" />
          <Button v-else @click="open({ pane: 'settings', page: 'servers' })">{{ t('connect') }}</Button>
        </Banner>
        <Banner v-if="fresh" :text="t('freshResult', { title: fresh.title })">
          <Button size="small" @click="show({ ...results, name: fresh.name })">{{ t('showResult') }}</Button>
          <Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="fresh = null" />
        </Banner>
        <!-- One at a time: every answer needs its own look. -->
        <Approval v-if="asks.length" :key="asks[0].id" :question="asks[0]" :foreign="asks[0].chat !== id" :place="asks.length > 1 ? t('place', { n: 1, all: asks.length }) : ''" />
        <Waiting v-if="view.queue.length" class="queue" :view="view" :back="takeBack" />
        <p v-if="card.kind === 'test'" class="muted ended">{{ t('testOnly') }}</p>
        <GoOn v-else-if="card.gone" :card="card" />
        <MessageBox v-else ref="box" data-keyboard flies="chat" :draft="draft" :submit="submit" :folder="card.folder" :tools="tools" :model="modelOf(card)" v-model:needs="needs" :begun="isLookOnly" :guest="card.guest" :helpers="!isLookOnly" @anew="anew(draft, card)" :working="working" :place="working ? t('writeMore') : ''" :suggestion="suggestion">
          <template #tools>
           <template v-if="!isLookOnly">
            <Pick v-model="mode" :label="t('mode')" :options="modes" />
            <Button kind="quiet" :icon="Bot" :label="t('handOver')" @click="handOver" />
           </template>
            <span class="tail">
              <Pick v-if="!isLookOnly && !card.guest" v-model="model" :label="t('model')" :options="models" :empty="t('noModel')" @open="look">{{ t('modelMoved') }}</Pick>
              <Level v-if="hasLevels" v-model="level" :meter="view.meter" />
              <Meter :view="view" />
            </span>
          </template>
          <template #buttons>
            <Button v-if="working" :icon="CircleStop" :label="t('stop')" @click="stop" />
          </template>
        </MessageBox>
      </div></div>
    </div>
    <HandOver v-if="handing" :chat="id" v-bind="handing" @close="handing = null" @started="handedOver" />
    <Dialog v-if="wantsAll" :title="t('allSure')" @close="wantsAll = false">
      <p>{{ t('allWarning') }}</p>
      <p v-if="card.guest === 'claude'">{{ t('allFolder') }}</p>
      <template #actions>
        <Button @click="wantsAll = false">{{ t('cancel') }}</Button>
        <Button kind="danger" @click="allowAll">{{ t('allYes') }}</Button>
      </template>
    </Dialog>
  </Pane>
</template>

<style scoped>
.tail {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-width: 0;
  margin-inline-start: auto;
}

.room {
  display: grid;
  grid-template-rows: minmax(var(--space-64), 1fr) minmax(0, auto);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  container-type: size;
}

/* The same room at both sides as those of the messages, so that both stay in line. */
.lower {
  overflow-y: scroll;
  padding-left: var(--space-12);
}

/* A question needs the space more than these do. */
@container (height < 640px) {
  .dock:has(> .approval) > :is(.tasks, .helpers, .queue) {
    display: none;
  }
}

/* For the bar. */
.chat {
  container: chat / inline-size;
}

.lines {
  display: flex;
  gap: var(--space-4);
  font-weight: var(--weight-regular);
}

.added {
  color: var(--color-success);
}

.removed {
  color: var(--color-danger);
}

/* The ground is darker then. */
.changes:hover > .lines {
  filter: brightness(0.9);
}

/* The path makes room for the branch, and so do the words. The more there is in the bar, the sooner. */
@container chat (width <= 400px) {
  :deep(.place:not(.bare) > .more) {
    display: none;
  }
}

@container chat (width < 560px) {
  .extra {
    font-size: 0;
  }
}

@container chat (width < 680px) {
  :deep(.buttons):has(> :nth-child(5 of .button, .badge)) .extra {
    font-size: 0;
  }
}

@container chat (width < 360px) {
  .sum {
    display: none;
  }
}

@container chat (width < 480px) {
  :deep(.buttons):has(> :nth-child(5 of .button, .badge)) {
    gap: 0;

    .sum {
      display: none;
    }
  }
}

@container chat (width < 800px) {
  :deep(.buttons):has(> :nth-child(6 of .button, .badge)) .extra {
    font-size: 0;
  }
}

@container chat (width < 560px) {
  :deep(.buttons):has(> :nth-child(6 of .button, .badge)) .sum {
    display: none;
  }
}

.upper {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  min-height: 0;
}

.thread {
  grid-row: 2;
}

.hint {
  position: relative;
  grid-row: 2;
  align-self: end;
  justify-self: center;
  width: 100%;
  max-width: 720px;
  padding: 0 var(--space-24);
  pointer-events: none;
}

.hint > span {
  padding: var(--space-4) var(--space-8);
  border-radius: var(--radius-4);
  background: var(--color-canvas);
}

.strip {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-8) var(--space-16);
  border-bottom: var(--border-thin) solid var(--color-border);
  background: var(--color-surface);
}

.strip > span {
  flex: 1;
}

.dock {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  width: 100%;
  max-width: 720px;
  margin: 0 auto;
  padding: var(--space-4) var(--space-24) var(--space-16);
}

.ended {
  text-align: center;
}
</style>
