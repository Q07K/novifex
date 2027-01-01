<script setup>
// The browser pane. The page itself is a window of its own that Rust lays over the box `view`, see pages.js.
import { ArrowLeft, ArrowRight, Bot, CircleStop, ExternalLink, Globe, MessageCirclePlus, Monitor, OctagonX, RotateCw, X } from '../ui/icons.js'
import { computed, onMounted, onUnmounted, ref, shallowRef, useId, useTemplateRef, watch } from 'vue'
import Bar from '../comments/Bar.vue'
import { isWorking } from '../chat/status.js'
import { pinsOf } from '../comments/board.js'
import { hearKeys } from '../comments/keys.js'
import OnPage from '../comments/OnPage.vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { inApp, openOutside, readyPages } from '../host.js'
import { attempt, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import { hostOf, isHere, portsIn, toAddress, whyNot } from './addresses.js'
import { follow } from './follow.js'
import { elementPiece } from './element.js'
import { act, allowParts, allowWanted, boardOn, closeBox, closeList, folderOf, go, goBack, goForward, holdFor, leave, openComment, pageOf, place, pressAt, reload, reply, rollAt, showPins, startPicking, step, stop, stopPicking } from './pages.js'
import PageList from './PageList.vue'
import { t } from './texts.js'

const props = defineProps({ at: { type: Object, required: true } })

const page = inApp ? pageOf(props.at) : null
const url = computed(() => page?.going || page?.url || page?.wanted || props.at.url || '')
/** Whether the page itself shows, and not something of ours in its place. */
const shows = computed(() => page && page.url && page.failed === null)
/** The model uses it. Between two actions it thinks, and the person has to know that it goes on. */
const used = computed(() => Boolean(page?.busy || (page?.by && isWorking(state.cards[page.by]))))
watch(used, (on) => on || page?.drive?.unpoint(), { immediate: true })
const halt = () => attempt(() => ask('chat', 'stop', { chat: page.by }))

// Address

const id = useId()
const field = useTemplateRef('field')
const typed = ref(url.value)
const wrong = ref(false)
watch(url, () => document.activeElement !== field.value && (typed.value = url.value))

function submit() {
  const address = toAddress(typed.value)
  wrong.value = !address
  if (!address) return
  typed.value = address
  if (page) visit(address)
}

function visit(address) {
  go(page, address, { allow: true })
  field.value.blur()
  typed.value = url.value
}

function restore() {
  if (wrong.value) return
  typed.value = url.value
}

// `open` of layout.js was called for a tab that is there already, and has put a new object in it.
watch(() => props.at, (at) => {
  if (!page) return void (typed.value = at.url ?? '')
  const wanted = at.url
  page.at = at
  if (wanted && wanted !== page.url) go(page, wanted)
})

// Pages on this computer

const ready = ref([])
const looking = ref(false)

/** Ports that the commands of the chat have talked about, such as "Local: http://localhost:5173/". */
function talkedAbout() {
  const view = state.chats[props.at.chat]
  if (!view) return []
  const answers = view.items.slice(-40).map(({ what }) => what.answered?.text ?? '')
  return portsIn([...Object.values(view.output), ...answers].join('\n'))
}

async function look() {
  if (looking.value) return
  looking.value = true
  ready.value = (await attempt(() => readyPages(talkedAbout()))) ?? []
  looking.value = false
}
if (page && !url.value) look()

const readyItems = computed(() => {
  if (ready.value.length) return ready.value.map(({ url, title }) => ({ label: [hostOf(url), title].filter(Boolean).join(' · '), icon: Monitor, checked: page?.url === url, run: () => visit(url) }))
  return [{ label: looking.value ? t('looking') : t('noReady'), disabled: true }]
})

// Messages

const problem = computed(() => {
  const why = page?.failed ?? null
  // The reason comes a moment after the empty page, and is none for the address that is on its way now.
  if (why === null || page.going || (why === 0 && page.loading && !page.next)) return null
  if (why === 'gone') return { title: t('gone'), text: t('goneText') }
  return { title: t('failed'), text: typeof why === 'number' ? t(whyNot(why)) : fromEngine(why) }
})
const parts = computed(() => {
  const [shown, rest] = [page.parts.slice(0, 2).join(', '), page.parts.length - 2]
  return rest > 0 ? t('partsMore', { hosts: shown, count: rest }) : shown
})

// The place of the page

const view = useTemplateRef('view')
const last = ref({ box: null })
let unfollow
onMounted(() => {
  if (page) unfollow = follow(view.value, (now) => (last.value = now))
})
onUnmounted(() => {
  unfollow?.()
  if (page) leave(page)
})
watch([last, shows], () => page && place(page, shows.value ? last.value : { box: null }))

/** A page that we draw. */
const drawn = useTemplateRef('drawn')
watch([drawn, () => page?.drawn], ([place]) => place?.replaceChildren(page.drawn.box))
watch(() => shows.value && page.drawn && t('page', { title: page.title }), (name) => name && (page.drawn.field.ariaLabel = name), { immediate: true })
/** What a script of it asks, in the words of the page. */
const answer = useTemplateRef('answer')
// Whoever used the page goes on here. Anybody else is not disturbed.
watch(answer, (box) => box && document.activeElement === page.drawn.field && (box.querySelector('input') ?? box.querySelector('.primary')).focus())
const asks = computed(() => page?.says && t(page.says.type === 'beforeunload' ? 'leaving' : 'says', { host: hostOf(page.url), message: page.says.message }))

// Comments on elements. The box for one covers the page, which stands still as a picture meanwhile.

const root = useTemplateRef('root')
const board = computed(() => page && boardOn(page))
const commenting = computed(() => Boolean(page?.picking && shows.value && last.value.box && (page.picked.length || page.pin)))
/** How much larger the page is here than it believes. Its picture fills the pane, also when that has another shape by now. */
const scale = computed(() => ({ x: page.width ? last.value.box.width / page.width : 1, y: page.height ? last.value.box.height / page.height : 1 }))
const toRoom = ({ x, y, width, height }) => ({ x: x * scale.value.x, y: y * scale.value.y, width: width * scale.value.x, height: height * scale.value.y })
const inPage = ({ x, y }) => ({ x: x / scale.value.x, y: y / scale.value.y })
const make = (picked, note) => elementPiece(picked, page.url, note)
/** After a full reload the box is a new one. It takes the keyboard if nothing else needs it. */
const keepsOut = () => page.found && !document.activeElement.contains(root.value)

/** On the picture: where the button went down, and the area drawn from there. */
let start = null
const area = shallowRef(null)
const placeOf = ({ offsetX: x, offsetY: y }) => ({ x, y })
function down(event) {
  start = event.button ? null : placeOf(event)
  if (start) event.target.setPointerCapture(event.pointerId)
}
function move(event) {
  if (!start) return
  const { x, y } = placeOf(event)
  const [width, height] = [Math.abs(x - start.x), Math.abs(y - start.y)]
  if (area.value || Math.max(width, height) > 4) area.value = { x: Math.min(x, start.x), y: Math.min(y, start.y), width, height }
}
/** The button can also have gone down somewhere else, for example on words in the box. */
function up(event) {
  if (!start) return
  const { x, y, width, height } = area.value ?? {}
  const [from, to] = [inPage({ x, y }), inPage({ x: x + width, y: y + height })]
  pressAt(page, inPage(placeOf(event)), event.shiftKey, area.value && { left: from.x, top: from.y, right: to.x, bottom: to.y })
  forget()
}
const forget = () => (start = area.value = null)
let rolling = false
async function roll(event) {
  if (rolling) return
  rolling = true
  const { x: clientX, y: clientY } = inPage(placeOf(event))
  await rollAt(page, { clientX, clientY, deltaX: event.deltaX, deltaY: event.deltaY })
  rolling = false
}
if (page) watch(() => [page.picking, page.document, JSON.stringify(pinsOf(board.value))], () => page.picking && showPins(page, pinsOf(board.value)))

/** Keys that the page itself gets come from browser.rs. */
hearKeys(root, (event) => {
  if (!page?.picking || event.key !== 'Escape') return
  stopPicking(page)
  event.preventDefault()
})

/** The Tab key goes through the page and on, in both directions. */
const before = useTemplateRef('before')
const after = useTemplateRef('after')
watch(() => page?.tabbed, ({ back }) => (back ? before.value.lastElementChild : after.value).focus())
function enter({ relatedTarget: from }) {
  const back = Boolean(from && view.value.compareDocumentPosition(from) & Node.DOCUMENT_POSITION_FOLLOWING)
  act(page, { focus: { back } })
}
</script>

<template>
  <section ref="root" class="browser" :aria-label="t('title')">
    <header class="spread">
      <div class="group">
        <Button kind="quiet" :icon="ArrowLeft" :label="t('back')" :disabled="!page?.back && !page?.past.length" @click="goBack(page)" />
        <Button class="forward" kind="quiet" :icon="ArrowRight" :label="t('forward')" :disabled="!page?.forward && !page?.ahead.length" @click="goForward(page)" />
        <Button v-if="page && (page.loading || page.going) && !page.stuck" kind="quiet" :icon="CircleStop" :label="t('stop')" @click="stop(page)" />
        <Button v-else kind="quiet" :icon="RotateCw" :label="t('reload')" :disabled="!page?.url && !problem" @click="reload(page)" />
      </div>
      <form class="address" @submit.prevent="submit">
        <component :is="isHere(url) || !url ? Monitor : Globe" :size="16" :aria-label="url ? t(isHere(url) ? 'here' : 'outside') : null" :aria-hidden="!url" />
        <input
          ref="field"
          :data-keyboard="url ? null : ''"
          v-model="typed"
          class="input"
          type="text"
          inputmode="url"
          spellcheck="false"
          autocomplete="off"
          :aria-label="t('address')"
          :placeholder="t('addressPlace')"
          :aria-invalid="wrong || null"
          :aria-describedby="wrong ? id : null"
          @focus="field.select()"
          @blur="restore"
          @input="wrong = false"
          @keydown.esc.prevent="((wrong = false), (typed = url), field.blur())"
        />
        <Badge v-if="used" class="busy" tone="info" :icon="Bot"><span>{{ t('model') }}</span></Badge>
        <span v-if="page?.loading || page?.going" class="loading" />
      </form>
      <div ref="before" class="group">
        <Button v-if="used" kind="quiet" :icon="CircleStop" :label="t('modelStop')" @click="halt" />
        <Menu v-if="page" :label="t('ready')" :items="readyItems">
          <template #button="{ props: button }"><Button v-bind="button" kind="quiet" :icon="Monitor" :label="t('ready')" @click="look" /></template>
        </Menu>
        <Button v-if="page" class="toggle" kind="quiet" :icon="MessageCirclePlus" :label="t(page.picking ? 'pickStop' : 'pick')" :aria-pressed="page.picking" :disabled="!shows" @click="page.picking ? stopPicking(page) : startPicking(page)" />
        <Button kind="quiet" :icon="ExternalLink" :label="t('openOutside')" :disabled="!url" @click="attempt(() => openOutside(url))" />
      </div>
    </header>

    <div class="messages">
      <p v-if="wrong" :id="id" class="wrong caption" role="alert"><OctagonX :size="16" aria-hidden="true" />{{ t('addressBad') }}</p>
      <template v-if="page">
        <div v-if="page.says && shows" ref="answer"><Banner tone="warning" :text="asks">
          <input v-if="page.says.type === 'prompt'" v-model="page.says.answer" class="input answer" type="text" :aria-label="page.says.message" @keydown.enter="reply(page, true)" />
          <Button v-if="page.says.type !== 'alert'" size="small" @click="reply(page, false)">{{ t(page.says.type === 'beforeunload' ? 'no' : 'cancel') }}</Button>
          <Button size="small" kind="primary" @click="reply(page, true)">{{ t(page.says.type === 'beforeunload' ? 'leave' : 'ok') }}</Button>
        </Banner></div>
        <Banner v-if="page.stuck && page.shown" tone="warning" :text="t('stuck')"><Button size="small" @click="reload(page)">{{ t('reload') }}</Button></Banner>
        <Banner v-if="page.late" :text="t('late', { host: hostOf(page.next) })"><Button size="small" @click="stop(page)">{{ t('stop') }}</Button></Banner>
        <Banner v-if="page.wanted && page.url" tone="warning" :text="t(page.form ? 'wantsForm' : isHere(page.wanted) ? 'wantsHere' : 'wants', { host: hostOf(page.wanted) })">
          <Button size="small" @click="page.wanted = ''">{{ t('no') }}</Button>
          <Button size="small" kind="primary" @click="allowWanted(page)">{{ t('allow') }}</Button>
        </Banner>
        <Banner v-if="page.parts.length" tone="warning" :text="t('parts', { hosts: parts })" :title="page.parts.join('\n')">
          <Button size="small" @click="allowParts(page)">{{ t('allow') }}</Button>
          <Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="page.parts = []" />
        </Banner>
        <Banner v-if="page.note" :text="t(page.note.name, page.note)"><Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="page.note = null" /></Banner>
      </template>
    </div>

    <div class="room">
      <div ref="view" class="view" :tabindex="shows && !page.drawn ? 0 : null" :aria-label="shows && !page.drawn ? t('page', { title: page.title }) : null" @focus="enter">
        <div v-if="shows && page.drawn" ref="drawn" class="sheet" />
        <PageList v-if="shows && page.list" :list="page.list" @choose="closeList(page, $event)" @close="page.list && closeList(page)" />
        <img v-if="shows && page.picture" :src="page.picture" alt="" />
        <Empty v-if="!page" :icon="Globe" :title="t('onlyApp')" :text="t('onlyAppText')">
          <Button v-if="toAddress(typed)" :icon="ExternalLink" @click="attempt(() => openOutside(toAddress(typed)))">{{ t('openOutside') }}</Button>
        </Empty>
        <Empty v-else-if="problem" :icon="OctagonX" :title="problem.title" :text="problem.text">
          <Button :icon="RotateCw" @click="reload(page)">{{ t('retry') }}</Button>
        </Empty>
        <Empty v-else-if="!page.url && page.wanted" :icon="Globe" :title="t(isHere(page.wanted) ? 'comesHere' : 'leaves')" :text="t('leavesText', { host: hostOf(page.wanted) })">
          <Button :icon="ExternalLink" @click="attempt(() => openOutside(page.wanted))">{{ t('openOutside') }}</Button>
          <Button kind="primary" @click="go(page, page.wanted, { allow: true })">{{ t('leavesOpen') }}</Button>
        </Empty>
        <div v-else-if="!page.url && !page.loading && !at.url" class="start">
          <Empty :icon="Globe" :title="t('empty')" :text="t(ready.length || looking ? 'emptyText' : 'emptyNone')" />
          <ul v-if="ready.length">
            <li v-for="item in ready" :key="item.url">
              <button type="button" class="row" @click="visit(item.url)">
                <Monitor :size="16" aria-hidden="true" /><span class="numbers">{{ hostOf(item.url) }}</span><span class="clip muted">{{ item.title }}</span>
              </button>
            </li>
          </ul>
          <p v-if="looking" class="muted" role="status">{{ t('looking') }}</p>
          <Button v-else :icon="RotateCw" @click="look">{{ t('again') }}</Button>
        </div>
      </div>

      <div v-if="commenting" class="over">
        <div class="over" @pointerdown="down" @pointermove="move" @pointerup="up" @pointercancel="forget" @wheel.prevent="roll" />
        <div v-if="area" class="area" :style="{ left: `${area.x}px`, top: `${area.y}px`, width: `${area.width}px`, height: `${area.height}px` }" />
        <OnPage
          :board="board" :picked="page.picked" :at="page.spot" :left="page.left" :pin="page.pin" :known="page.known" :place="toRoom" :room="last.box" :own="page.at.chat" :folder="folderOf(page)" :make="make" :found="keepsOut()"
          @step="step(page, $event)" @close="closeBox(page)" @posted="holdFor(page, $event)" @waits="closeBox(page)"
        />
      </div>
    </div>

    <span ref="after" class="unseen" tabindex="-1" />
    <Bar v-if="page?.picking" :board="board" :lost="page.lost" :own="page.at.chat" :folder="folderOf(page)" @stop="stopPicking(page)" @open="openComment(page, $event)" />
  </section>
</template>

<style scoped>
.browser {
  position: relative;
  display: grid;
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  background: var(--color-canvas);
  container-type: inline-size;
}

header {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 48px;
  padding: 0 var(--space-8);
  /* As in ui/Pane.vue. */
  line-height: 24px;
}

.group {
  display: flex;
  flex: none;
}

/* An empty box around half of the buttons would be the loudest thing here. */
.group :deep(.quiet:disabled) {
  --line: transparent;
  background: transparent;
}

.toggle[aria-pressed='true'] {
  background: var(--tint-picked);
}

.address {
  position: relative;
  flex: 1;
  min-width: 0;
}

.address > svg {
  position: absolute;
  inset-block: 8px;
  inset-inline-start: var(--space-8);
  color: var(--color-text-muted);
  pointer-events: none;
}

.address .input {
  padding-inline-start: var(--space-32);
  text-overflow: ellipsis;
}

.busy {
  position: absolute;
  inset-block-start: 4px;
  inset-inline-end: var(--space-4);
}

/* A thin line that moves along the bottom of the field while something loads. */
.loading {
  position: absolute;
  inset: auto var(--space-8) 0;
  height: 2px;
  overflow: hidden;
}

.loading::after {
  content: '';
  position: absolute;
  inset: 0 auto 0 0;
  width: 30%;
  background: var(--color-accent);
  animation: along 1.2s linear infinite;
}

@keyframes along {
  from {
    translate: -100%;
  }

  to {
    translate: 334%;
  }
}

.messages {
  display: grid;
  gap: var(--space-8);
}

.messages:not(:empty) {
  padding: var(--space-8);
}

.answer {
  flex: 0 1 240px;
  min-width: 80px;
}

.wrong > svg {
  color: var(--color-danger-mark);
}

.wrong {
  display: flex;
  gap: var(--space-4);
  color: var(--color-danger);
}

/* The page of the browser is a window with sharp corners, which would cover the round ones of the pane. */
.room {
  position: relative;
  min-height: 0;
  margin: 0 var(--space-4) var(--space-4);
}

.over {
  position: absolute;
  inset: 0;
}

.area {
  position: absolute;
  border: var(--border-thin) solid var(--color-accent);
  pointer-events: none;
}

.view {
  position: relative;
  display: grid;
  height: 100%;
  overflow: auto;
}

.view:focus-visible {
  outline-offset: -2px;
}

.sheet {
  position: absolute;
  inset: 0;
  overflow: hidden;
}

.sheet > :deep(.drawn-page) {
  position: relative;
  height: 100%;
}

.sheet :deep(canvas) {
  display: block;
}

/* It has the keyboard, but the page shows where in it that is. */
.sheet :deep(textarea) {
  position: absolute;
  width: 1px;
  height: 1em;
  padding: 0;
  border: 0;
  opacity: 0;
  pointer-events: none;
  resize: none;
}

.view > img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}

.start {
  display: grid;
  gap: var(--space-8);
  width: min(100%, var(--layout-reading));
  margin: auto;
  padding: var(--space-16);
  justify-items: center;
}

.start ul {
  width: 100%;
  padding: 0;
  list-style: none;
}

@container (width < 560px) {
  .busy span {
    display: none;
  }
}

@container (width < 400px) {
  .forward {
    display: none;
  }
}
</style>
