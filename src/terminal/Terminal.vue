<script setup>
// The pane of a terminal. The shell runs in the desktop app and goes on when this page does not see it, see shell.js.
import { FitAddon } from '@xterm/addon-fit'
import { SearchAddon } from '@xterm/addon-search'
import { Unicode11Addon } from '@xterm/addon-unicode11'
import { WebLinksAddon } from '@xterm/addon-web-links'
import { Terminal } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import { ChevronDown, ClipboardPaste, Copy, Eraser, MessageCirclePlus, RotateCw, Search, SquareTerminal, TextSelect } from '../ui/icons.js'
import { computed, inject, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { isHere } from '../browser/addresses.js'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { showFile } from '../files/open.js'
import * as host from '../host.js'
import { enter } from '../layout/keyboard.js'
import { chatNear, open, used } from '../layout/layout.js'
import { openMenu } from '../layout/menu.js'
import { runsWhile } from '../layout/unsaved.js'
import { panes } from '../panes.js'
import { addPiece, piece } from '../pieces.js'
import { readBranch } from '../projects/branch.js'
import Place from '../projects/Place.vue'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { words } from '../words.js'
import { onTheme, themeNow } from './colours.js'
import Find from './Find.vue'
import { isFree, putInto } from './into.js'
import { actionOf, bytesOf, imeKeys, isAnswer, isOfBrowser } from './keys.js'
import { pathLinks } from './links.js'
import { brought, live } from './live.js'
import { last, newTerminal } from './open.js'
import { endOf, hasPrompt, isAtWork, lastCommand, linesOf } from './output.js'
import { clean, oneLine, toKeys } from './paste.js'
import { atRest } from './rest.js'
import { forget } from './serve.js'
import { shellOf } from './shell.js'

const props = defineProps({ at: { type: Object, required: true } })

const t = words({
  en: {
    title: 'Terminal', shells: 'New terminal with another shell', shell: 'Shell', find: 'Find', toChat: 'Add to the chat', restart: 'Restart', starting: 'Starting the shell …', typing: 'Type a command',
    needsApp: 'Terminals only work in the app', needsAppText: 'This page is open in a browser, which cannot start a shell. Open the folder in the Novifex app.',
    failed: 'The terminal could not be opened', retry: 'Try again', ended: 'Ended (code {code})',
    copy: 'Copy', paste: 'Paste', all: 'Select all', clear: 'Clear', link: 'Ctrl+click opens {what}', output: 'Terminal output', outputOff: 'Terminal output. To read it with a screen reader, turn that on in the menu.', reader: 'Read by a screen reader',
    several: 'Paste {n} lines?', severalText: 'The shell runs each line as soon as the next one comes. Look at them first.', oneLine: 'As one line', cancel: 'Cancel',
    stop: 'Stop the command and restart?', stopText: 'Something is still running in this terminal. It ends when the shell restarts.', stopNow: 'Stop and restart',
  },
  ko: {
    title: '터미널', shells: '다른 셸로 새 터미널 열기', shell: '셸', find: '찾기', toChat: '채팅에 넣기', restart: '다시 시작', starting: '셸을 시작하는 중 …', typing: '명령 입력',
    needsApp: '터미널은 앱에서만 쓸 수 있습니다', needsAppText: '지금 화면은 브라우저로 연 것이라 셸을 시작할 수 없습니다. Novifex 앱에서 열어 주세요.',
    failed: '터미널을 열지 못했습니다', retry: '다시 시도', ended: '끝남 (코드 {code})',
    copy: '복사', paste: '붙여넣기', all: '모두 선택', clear: '지우기', link: 'Ctrl을 누르고 클릭하면 열립니다: {what}', output: '터미널 출력', outputOff: '터미널 출력. 화면 낭독기로 읽으려면 메뉴에서 켜세요.', reader: '화면 낭독기로 읽기',
    several: '{n}줄을 붙여넣을까요?', severalText: '줄이 넘어갈 때마다 앞줄이 바로 실행됩니다. 내용을 먼저 확인하세요.', oneLine: '한 줄로', cancel: '취소',
    stop: '명령을 멈추고 다시 시작할까요?', stopText: '이 터미널에서 명령이 아직 돌고 있습니다. 셸을 다시 시작하면 멈춥니다.', stopNow: '멈추고 다시 시작',
  },
})

const { id } = props.at
const tab = inject('tab')
/** As in the tab: the person and the model call it by its number. */
const title = computed(() => panes.terminal.title(props.at))

/** The size of a page may change many times while its edge is dragged. */
const REST = 100
/** What "to the chat" takes when no line looks like the one of a command. */
const LINES = 40
/** As much as a piece keeps, see pieces.js. */
const MOST = 1580

// The screen

const box = useTemplateRef('box')
const term = new Terminal({
  allowProposedApi: true,
  cursorInactiveStyle: 'outline',
  fontSize: 14,
  // An address that a program hides behind other words.
  linkHandler: { activate: openLink, hover: (_, url) => over(url), leave: () => over('') },
  minimumContrastRatio: 4.5,
  // It costs time with each line, so it is there only for those who need it.
  screenReaderMode: last.reader,
  scrollback: 10_000,
})
watch(() => last.reader, (now) => (term.options.screenReaderMode = now))
const [fitter, search] = [new FitAddon(), new SearchAddon()]
const shell = shellOf(term, id, host, () => {
  fit()
  take()
})
const { state } = shell
const isReady = computed(() => state.stage === 'ready')
const hasEnded = computed(() => state.ended !== null)

const colour = () => (term.options.theme = themeNow())
function fit() {
  if (!tab.shown || !box.value?.clientWidth) return
  fitter.fit()
  // With a new size, xterm 6.0.0 draws the last selection again, even if it is gone.
  if (!term.hasSelection()) term.clearSelection()
}
let resting
const watcher = new ResizeObserver(() => {
  clearTimeout(resting)
  resting = setTimeout(() => isReady.value && fit(), REST)
})
watch(() => tab.shown, (now) => now && isReady.value && nextTick(fit))

function over(what) {
  box.value.title = what && t('link', { what })
}
function openLink(event, url) {
  if (!event.ctrlKey) return
  if (isHere(url)) open({ pane: 'browser', url, chat: props.at.chat }, { where: 'side' })
  else attempt(() => host.openOutside(url))
}
const known = async (paths) => (await ask('files', 'known', { folder: props.at.folder, paths })).map((found) => (found.folder ? null : found))
const openPath = (event, { path, line }) => event.ctrlKey && showFile({ folder: props.at.folder, path, line, chat: props.at.chat })

const begin = () => shell.start(props.at)
let deafen
let isGone = false
onMounted(async () => {
  if (!host.inApp) return
  term.options.fontFamily = getComputedStyle(document.documentElement).getPropertyValue('--font-code')
  colour()
  deafen = onTheme(colour)
  term.loadAddon(fitter)
  term.loadAddon(search)
  term.loadAddon(new Unicode11Addon())
  term.unicode.activeVersion = '11'
  term.loadAddon(new WebLinksAddon(openLink, { hover: (_, url) => over(url), leave: () => over('') }))
  term.registerLinkProvider(pathLinks(() => term.buffer.active, known, openPath, over))
  // It measures a letter when it opens, so the font has to be there by then. If it cannot be loaded, the next one is used.
  await Promise.allSettled(['', 'bold '].map((weight) => document.fonts.load(`${weight}14px D2Coding`)))
  if (isGone) return
  term.open(box.value)
  term.textarea.ariaLabel = t('typing')
  term.attachCustomKeyEventHandler(onKey)
  // xterm listens to the same ones, and it has to be first.
  term.textarea.addEventListener('compositionstart', () => {
    // The letter comes only when it is finished, and nothing of the model may get in before it.
    person.value = true
    ime.begin()
  })
  term.textarea.addEventListener('compositionend', ({ data }) => ime.end(data))
  watcher.observe(box.value)
  fit()
  begin()
})
onBeforeUnmount(() => {
  isGone = true
  shell.leave()
  live.delete(id)
  forget(id)
  watcher.disconnect()
  clearTimeout(resting)
  deafen?.()
  term.dispose()
})
const textOf = (lines) => linesOf(term.buffer.active, lines).join('\n')
/** What the model has opened belongs to the person as soon as they use it, see use.js. */
const person = ref(false)
if (host.inApp) {
  const works = ref(false)
  let known = false
  const look = () => {
    known ||= hasPrompt(linesOf(term.buffer.active, 1))
    works.value = isAtWork(term.buffer.active, known)
  }
  term.onWriteParsed(look)
  // A page that loads again gets what was printed before.
  watch(() => state.stage, (stage) => ((known = stage === 'ready' && hasPrompt(linesOf(term.buffer.active))), look()))
  const isBusy = () => state.busy || (works.value && !hasEnded.value)
  runsWhile(isBusy)
  // A command can change the branch, and nobody tells the app.
  const commands = atRest(() => readBranch(props.at.folder), isBusy)
  term.onData(commands.typed)
  term.onWriteParsed(commands.printed)
  onBeforeUnmount(commands.end)
  let isModels = false
  const type = (text) => {
    isModels = true
    term.input(text.replace(/\r?\n/g, '\r'))
    isModels = false
  }
  term.onData((text) => {
    if (!isModels && !isAnswer(text)) person.value = true
  })
  watch(() => [props.at, state.number, state.name, state.busy, state.ended, state.stage === 'failed' && state.why, person.value], ([at, number, name, busy, ended, failed, person]) => live.set(id, { at, number, name, busy, ended, failed, person, text: textOf, type }), { immediate: true })
}

// Keys

const ime = imeKeys()
function onKey(event) {
  if (event.type === 'keyup') ime.up(event)
  if (event.type !== 'keydown') return true
  const action = actionOf(event, term.hasSelection())
  // It goes on to layout/keys.js or to the browser. When the shell is gone, Tab leads to the button.
  if (action === 'window' || (hasEnded.value && event.code === 'Tab')) return false
  const ours = { copy, paste: pasteCopied, find }[action]
  const bytes = bytesOf(event)
  const isDone = ime.down(event, ours ?? (bytes ? () => term.input(bytes) : null))
  if (isDone || ours || isOfBrowser(event)) event.preventDefault()
  if (!isDone) ours?.()
  return !isDone && !ours
}

/** What was typed while this page was still loading, see layout/keyboard.js. xterm only hears what the browser itself writes. */
function typedBefore(event) {
  if (event instanceof InputEvent) return
  term.input(event.target.value)
  event.target.value = ''
}

// Copy and paste

function copy() {
  const text = term.getSelection()
  if (!text) return
  attempt(() => navigator.clipboard.writeText(text))
  // The next Ctrl+C is for the program again.
  term.clearSelection()
}

/** Lines that wait for the person to say what should happen. */
const question = shallowRef(null)
const type = (text) => (term.input(toKeys(text, term.modes.bracketedPasteMode)), term.focus())
/** `foreign`: the text comes from a model and not from the person. */
function paste(raw, foreign = false) {
  const text = clean(raw)
  if (!text) return
  // Also while the question below is open.
  person.value = true
  if (text.includes('\n') && (foreign || !term.modes.bracketedPasteMode)) question.value = text.split('\n')
  else type(text)
}
const pasteCopied = () => attempt(async () => paste(await host.clipboardText()))
function answer(text) {
  question.value = null
  // The dialog gives the keyboard back when it is gone.
  nextTick(() => type(text))
}

/** A command from a code block in the chat, see into.js. */
function take() {
  if (!isReady.value || !brought.has(id)) return
  const text = brought.get(id)
  const free = isFree({ ...state, text: textOf })
  // As long as it waits here, `putInto` takes another one.
  if (!free) putInto(props.at.folder, text, props.at.chat)
  brought.delete(id)
  if (free) paste(text, true)
}
watch(() => brought.get(id), take)

// The other things to do

const finder = useTemplateRef('finder')
const finding = ref(false)
function find() {
  if (finding.value) finder.value.focus()
  finding.value = true
}
function found() {
  finding.value = false
  term.focus()
}

function toChat() {
  const { chat = chatNear(used()), folder } = props.at
  const lines = linesOf(term.buffer.active)
  const selected = term.getSelection()
  const last = selected ? null : lastCommand(lines)
  const text = selected || last?.text || lines.slice(-LINES).join('\n')
  if (!text.trim()) return
  addPiece(chat || 'new', piece({ kind: 'terminal', title: last?.command || state.name, from: folder, text: endOf(text, MOST) }))
  open(chat ? { pane: 'chat', chat } : { pane: 'new', folder }, { where: 'side' })
}

/** Only the shell knows where its line stands, so it has to clear the screen. A program that runs keeps what it shows. */
function clear() {
  if (!state.busy && !hasEnded.value) term.input(state.shell === 'cmd' ? '\x1bcls\r' : '\x0c')
  term.write('\x1b[3J')
}

const asking = ref(false)
async function restart() {
  if (state.busy && !asking.value) return (asking.value = true)
  asking.value = false
  const again = shell.again(props.at)
  // It holds what is typed until the new shell is there.
  enter(tab.id)
  await again
  term.focus()
}

const shells = shallowRef([])
onMounted(async () => (shells.value = await host.shells().catch(() => [])))
const shellItems = computed(() => shells.value.map((one) => ({ label: one.name, checked: one.id === state.shell, run: () => newTerminal({ folder: props.at.folder, shell: one.id, chat: props.at.chat }) })))

const act = (run) => () => (run(), term.focus())
const showMenu = (event) => openMenu(event, t('title'), [
  { label: t('copy'), icon: Copy, keys: 'Ctrl+C', disabled: !term.hasSelection(), run: act(copy) },
  { label: t('paste'), icon: ClipboardPaste, keys: 'Ctrl+V', disabled: hasEnded.value, run: pasteCopied },
  { label: t('all'), icon: TextSelect, run: act(() => term.selectAll()) },
  { label: t('find'), icon: Search, keys: 'Ctrl+Shift+F', run: find },
  null,
  { label: t('toChat'), icon: MessageCirclePlus, run: toChat },
  { label: t('clear'), icon: Eraser, run: act(clear) },
  null,
  { label: t('reader'), checked: last.reader, run: act(() => (last.reader = !last.reader)) },
])
</script>

<template>
  <Pane class="terminal" :title="title" fixed :aria-busy="host.inApp && state.stage === 'starting'">
    <template #title><Place :folder="at.folder" /></template>
    <template v-if="host.inApp" #buttons>
      <Menu v-if="state.name" :label="t('shells')" :items="shellItems">
        <template #button="{ props: button }">
          <Button v-bind="button" kind="quiet" class="shell" :title="t('shells')">{{ state.name }}<ChevronDown :size="16" aria-hidden="true" /></Button>
        </template>
      </Menu>
      <Button kind="quiet" :icon="Search" :label="t('find')" :disabled="!isReady" @click="find" />
      <Button kind="quiet" :icon="RotateCw" :label="t('restart')" :disabled="!isReady" @click="restart()" />
      <span class="to-chat"><Button :icon="MessageCirclePlus" :title="t('toChat')" :disabled="!isReady" @click="toChat">{{ t('toChat') }}</Button></span>
    </template>

    <Empty v-if="!host.inApp" :icon="SquareTerminal" :title="t('needsApp')" :text="t('needsAppText')" />
    <div v-else class="inside">
      <Find v-if="finding" ref="finder" :search="search" @close="found" />
      <Empty v-if="state.stage === 'failed'" :icon="SquareTerminal" :title="t('failed')" :text="fromEngine(state.why)"><Button @click="begin">{{ t('retry') }}</Button></Empty>
      <p v-else-if="!state.name" class="muted wait" role="status">{{ t('starting') }}</p>
      <div v-show="state.stage !== 'failed'" ref="box" class="box" data-keyboard role="group" :aria-label="t(last.reader ? 'output' : 'outputOff')" @contextmenu.capture="showMenu" @paste.capture.prevent.stop="paste($event.clipboardData.getData('text/plain'))" @input="typedBefore" />
      <footer v-if="hasEnded" role="status">
        <span>{{ t('ended', { code: state.ended }) }}</span>
        <Button size="small" :icon="RotateCw" @click="restart()">{{ t('restart') }}</Button>
      </footer>
    </div>
  </Pane>

  <Dialog v-if="question" :title="t('several', { n: question.length })" @close="question = null">
    <p>{{ t('severalText') }}</p>
    <pre class="lines" tabindex="0">{{ question.join('\n') }}</pre>
    <template #actions>
      <Button kind="quiet" @click="question = null">{{ t('cancel') }}</Button>
      <Button @click="answer(oneLine(question.join('\n')))">{{ t('oneLine') }}</Button>
      <Button kind="primary" @click="answer(question.join('\n'))">{{ t('paste') }}</Button>
    </template>
  </Dialog>
  <Dialog v-if="asking" :title="t('stop')" @close="asking = false">
    <p>{{ t('stopText') }}</p>
    <template #actions>
      <Button @click="asking = false">{{ t('cancel') }}</Button>
      <Button kind="danger" @click="restart()">{{ t('stopNow') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.terminal {
  container-type: inline-size;
}

.shell {
  gap: var(--space-4);
}

.inside {
  display: flex;
  flex-direction: column;
  height: 100%;
}

/* The empty screen lies there already. */
.wait {
  position: absolute;
  z-index: 1;
  padding: var(--space-12) var(--space-16);
}

.box {
  flex: 1;
  min-height: 0;
  overflow: clip;
}

.box :deep(.xterm) {
  --vscode-scrollbar-shadow: var(--color-shadow);
  height: 100%;
  padding: var(--space-8) 0 0 var(--space-16);
}

/* It lies behind the text, black and with a scrollbar that does nothing. */
.box :deep(.xterm-viewport) {
  overflow: hidden;
  background: transparent;
}

/* The Korean letter that is being put together. */
.box :deep(.composition-view) {
  background: var(--color-selected);
  color: var(--color-text);
}

footer {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  padding: var(--space-8) var(--space-16);
  border-top: var(--border-thin) solid var(--color-border);
}

/* The first three lines. The others are there for those who scroll. */
.lines {
  max-height: calc(3 * 20px + 2 * var(--space-8));
  padding: var(--space-8) var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  font: var(--text-code);
}

@container (width < 560px) {
  .to-chat {
    --room: narrow;
  }
}
</style>
