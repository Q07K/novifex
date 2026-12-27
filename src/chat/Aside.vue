<script setup>
// Questions beside the main chat, which does not notice them. They are in chats of their own, one for each first question.
import { CircleStop, History, Maximize2, OctagonX, Plus } from '../ui/icons.js'
import { computed, onBeforeUnmount, provide, reactive, ref, useId, useTemplateRef, watch } from 'vue'
import { sendBox } from '../comments/sent.js'
import { ask } from '../engine.js'
import { titleFromEngine } from '../engine-words.js'
import { open, openToWrite } from '../layout/layout.js'
import { boxOf } from '../layout/same.js'
import { lookOf } from '../layout/states.js'
import { addPiece, draftOf } from '../pieces.js'
import { attempt, hold, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { words } from '../words.js'
import { anew } from './anew.js'
import Approval from './Approval.vue'
import { hasLostServer } from './choices.js'
import MessageBox from './MessageBox.vue'
import Meter from './Meter.vue'
import { modelOf, namesOf, piecesOf } from './pictures.js'
import { fromText, textOf } from './said.js'
import Status from './Status.vue'
import { isWorking } from './status.js'
import { t } from './texts.js'
import Thread from './Thread.vue'
import Waiting from './Waiting.vue'

const props = defineProps({ at: { type: Object, required: true } })
const own = words({
  en: { main: 'Main chat', knows: 'It knows this chat up to here and changes nothing.', asChat: 'Open as a chat' },
  ko: { main: '본 채팅', knows: '이 채팅의 지금까지 내용을 알고, 아무것도 바꾸지 않습니다.', asChat: '채팅으로 열기' },
})

const main = computed(() => state.cards[props.at.chat])
/** The chat of the question that is shown, or '' before the first one and when it was removed. */
const id = computed(() => (state.cards[props.at.side] ? props.at.side : ''))
const view = computed(() => state.chats[id.value])
const working = computed(() => isWorking(view.value?.card))
const asks = computed(() => Object.values(state.asks).filter(({ chat }) => chat === id.value))
const earlier = computed(() => Object.values(state.cards).filter((card) => card.parent === props.at.chat && card.kind === 'side').sort((a, b) => b.changed - a.changed))
const draft = draftOf(boxOf(props.at))
const thread = useTemplateRef('thread')
const box = useTemplateRef('box')

/** What the main chat does. Its helpers ask in its name. */
const now = computed(() => {
  const question = Object.values(state.asks).find(({ chat }) => chat === props.at.chat || (state.cards[chat]?.kind === 'agent' && state.cards[chat].parent === props.at.chat))
  if (!question) return lookOf(main.value)
  const look = lookOf({ state: 'asking' })
  return { ...look, word: `${look.word}: ${titleFromEngine(question.title)}` }
})

const stands = useId()

const error = ref('')
const slow = ref(false)
let held
let timer
function enter() {
  leave()
  error.value = ''
  slow.value = false
  if (!id.value) return
  timer = setTimeout(() => (slow.value = true), 300)
  held = hold(id.value)
  held.ready.catch((failed) => (error.value = failed.message))
}
function leave() {
  clearTimeout(timer)
  held?.release()
  held = null
}
watch(id, enter, { immediate: true })
onBeforeUnmount(leave)

function start() {
  props.at.side = ''
  box.value.focus()
}

async function submit(draft, when) {
  const [text, pictures] = [textOf(draft), namesOf(draft.pieces)]
  if (id.value) {
    // Its server was removed, so it goes on with the model of the main chat.
    if (view.value && hasLostServer(view.value.card)) {
      const { server, model } = main.value
      await ask('chat', 'set_model', { chat: id.value, server, model })
    }
    await ask('chat', 'send', { chat: id.value, text, pictures, when, seen: view.value?.lines })
    return thread.value?.toEnd()
  }
  const { chat } = await ask('chat', 'side', { chat: props.at.chat, text, pictures })
  props.at.side = chat
  // It starts with the name of the main chat, which would make all of them look the same.
  const title = draft.text.trim().split('\n')[0] || draft.pieces[0]?.title
  if (title) await attempt(() => ask('chat', 'rename', { chat, title }))
}

function takeBack({ text, pictures }) {
  const old = fromText(text)
  draft.text = [draft.text, old.text].filter((part) => part.trim()).join('\n\n')
  draft.pieces.push(...old.pieces.map((one) => ({ ...one, id: crypto.randomUUID() })), ...piecesOf(pictures))
  box.value.focus()
}

const toMain = () => open({ pane: 'chat', chat: props.at.chat })
/** Into the message box of the main chat. `now` sends it with all that is in there, and the person stays here. */
function quote(item, now) {
  addPiece(props.at.chat, item)
  if (now) attempt(() => sendBox(props.at.chat))
  else openToWrite({ pane: 'chat', chat: props.at.chat })
}

const opened = reactive(new Set())
provide('chat', {
  get id() {
    return id.value
  },
  view,
  opened,
  toggle: (key) => opened.delete(key) || opened.add(key),
  quote,
  quotesTo: props.at.chat,
  // Over the questions, not over the main chat.
  show: (at) => open(at),
})
</script>

<template>
  <Pane v-if="main" :title="t('side')" fixed @dragover="box?.drag($event)" @drop="box?.drop($event)">
    <template #title>
      <button type="button" class="parent" :aria-label="`${t('openParent')}: ${main.title}`" :aria-describedby="stands" :title="`${t('openParent')}: ${main.title}\n${now.word}`" @click="toMain">
        <component :is="now.icon" :size="16" :class="[now.tone, { turns: now.turns }]" aria-hidden="true" />
        <span class="name clip">{{ main.title }}</span>
        <span :id="stands" class="caption muted clip">{{ own('main') }} · {{ now.word }}</span>
      </button>
    </template>
    <template #buttons>
      <Button v-if="id" kind="quiet" :icon="Plus" :label="t('sideNew')" @click="start" />
      <Menu v-if="earlier.length" :label="t('sideEarlier')" :icon="History" :items="earlier.map((card) => ({ label: card.title, checked: card.id === id, run: () => (at.side = card.id) }))" />
      <Button v-if="id" kind="quiet" :icon="Maximize2" :label="own('asChat')" @click="open({ pane: 'chat', chat: id })" />
    </template>
    <div class="room">
      <Thread v-if="view" :key="id" ref="thread" class="thread" own :view="view" :working="working" @continue="(hide) => attempt(() => ask('chat', 'continue', { chat: id, hide }))" />
      <Empty v-else-if="error" :icon="OctagonX" :title="t('cannotOpen')" :text="error"><Button @click="enter">{{ t('again') }}</Button></Empty>
      <p v-else-if="id" class="muted about" role="status">{{ slow ? t('loading') : '' }}</p>
      <p v-else class="muted about">{{ own('knows') }}</p>
      <div class="lower"><div class="dock">
        <Approval v-for="question in asks.slice(0, 1)" :key="question.id" :question="question" />
        <Banner v-if="error && view" tone="danger" :text="error" />
        <Waiting v-if="view?.queue.length" :view="view" :back="takeBack" />
        <Status v-if="view" :view="view" />
        <MessageBox ref="box" data-keyboard :draft="draft" :submit="submit" :folder="main.folder" :guest="id ? main.guest : ''" :tools="main.guest ? null : ((view?.card ?? main).with ?? [])" :model="modelOf(main)" begun :place="t('sidePlace')" :working="working" @anew="anew(draft, main)">
          <template v-if="view" #tools><span class="tail"><Meter :view="view" /></span></template>
          <template #buttons><Button v-if="working" :icon="CircleStop" :label="t('stop')" @click="attempt(() => ask('chat', 'stop', { chat: id }))" /></template>
        </MessageBox>
      </div></div>
    </div>
  </Pane>
</template>

<style scoped>
.tail {
  margin-inline-start: auto;
}

.room {
  display: grid;
  grid-template-rows: minmax(var(--space-64), 1fr) minmax(0, auto);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  container-type: size;
}

/* Its icon stands where that of other pages does, and the ground under the mouse reaches a little further. */
.parent {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
  height: var(--control-medium);
  margin-inline-start: calc(-1 * var(--space-8));
  padding: 0 var(--space-8);
  border: 0;
  border-radius: var(--radius-8);
  background: transparent;
  text-align: start;
}

.parent:hover {
  background: var(--button-hover);
}

.parent > svg {
  flex: none;
}

.name {
  font-weight: var(--weight-medium);
}

/* What it waits for can be long, but its title should stay readable. A short state is not cut at all. */
.parent > .muted {
  flex: 0 1000 auto;
  min-width: var(--space-64);
}

.info {
  color: var(--color-info);
}

.warning {
  color: var(--color-warning-mark);
}

.danger {
  color: var(--color-danger-mark);
}

.turns {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}

.about {
  align-self: center;
  padding: var(--space-16);
  text-align: center;
}

/* The same room at both sides as those of the messages, so that both stay in line. */
.lower {
  overflow-y: scroll;
  padding-left: var(--space-12);
}

.dock {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  width: 100%;
  max-width: 720px;
  margin: 0 auto;
  padding: var(--space-4) var(--space-16) var(--space-16);
}

.thread :deep(.inner) {
  padding-inline: var(--space-16);
}

/* The answer needs the space more. */
@container (height < 320px) {
  .dock > .status {
    display: none;
  }
}
</style>
