<script setup>
// Where the person writes. `draft` is {text, pieces} and stays with whoever gives it, so nothing is lost when a pane
// closes. `submit(draft, when)` sends it; if that fails, the text stays and the reason is shown.
import { ArrowUp, Plus } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, useTemplateRef, watch } from 'vue'
import { programOf } from '../context/texts.js'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { aboutWithPlace } from '../extend/about.js'
import { DRAG_TYPE, dropped, piece } from '../pieces.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { choicesOf, COMMANDS, commandIn, found, oldCommandIn, skillFor, skillLike } from './commands.js'
import { cancel, lift, takeOff } from './flight.js'
import { isBlind, isPicture, KINDS, MOST, pictureFile, pictureFrom, t as tp } from './pictures.js'
import Pieces from './Pieces.vue'
import { linesOf, skillIn } from './said.js'
import { extrasIn, t } from './texts.js'

const emit = defineEmits(['sent', 'anew'])
const props = defineProps({
  draft: { type: Object, required: true },
  submit: { type: Function, required: true },
  place: { type: String, default: '' },
  /** What the person may want to say. It shows in the empty box, and Tab puts it in. */
  suggestion: { type: String, default: '' },
  /** The chat is at work, so a message can go out now or afterwards. */
  working: Boolean,
  /** For the list of skills. */
  folder: { type: String, default: '' },
  /** The other program that works on the chat, where a message reaches it alone. Then it knows its own commands. */
  guest: { type: String, default: '' },
  /** The extra tools of the chat. Null if another program works on it. */
  tools: { type: Array, default: null },
  /** This chat cannot get more tools. */
  begun: Boolean,
  /** What else was chosen for this message, in one text. */
  choices: { type: String, default: '' },
  /** [server, model], to say it if the model cannot see pictures. Null if another program works on the chat. */
  model: { type: Array, default: null },
  /** The commands of the app work here. They need a chat that has begun. */
  helpers: Boolean,
  sendLabel: { type: String, default: '' },
  /** The box turns into the message it sends: 'chat' in a chat, 'new' where the chat begins with it. */
  flies: { type: String, default: '' },
  focus: Boolean,
})
/** The extra tools that the skill in the message needs and the chat does not have. */
const needs = defineModel('needs', { type: Array, default: () => [] })

/** Longer than this, pasted text becomes a piece, so that the person still sees their own words. */
const LONG = 1500
const LINES = 20
/** Characters that all pieces may have together. It is more than any model takes in one message. */
const ROOM = 1_000_000

const id = useId()
const box = useTemplateRef('box')
const area = useTemplateRef('area')
const list = useTemplateRef('list')
const popup = useTemplateRef('popup')
const file = useTemplateRef('file')
const busy = ref(false)
const error = ref('')
/** Why something was not put into the message. */
const left = ref('')
const over = ref(false)
const isEmpty = computed(() => !props.draft.text.trim() && !props.draft.pieces.length)

/** The suggestion while it shows. */
const offered = computed(() => (props.draft.text || props.draft.pieces.length || busy.value || over.value ? '' : props.suggestion))
async function take() {
  props.draft.text = offered.value
  await nextTick()
  area.value.focus()
  area.value.setSelectionRange(props.draft.text.length, props.draft.text.length)
}

// Pictures
/** They are made smaller first. A message that is sent in the meantime waits for them. */
let adding = Promise.resolve()
const add = (files) => (adding = adding.then(() => addFiles(files)))
const pictures = computed(() => props.draft.pieces.filter(isPicture).length)
const blind = ref(false)
watch(() => pictures.value > 0 && props.model && JSON.stringify(props.model), async (model) => {
  blind.value = false
  const now = model && (await isBlind(JSON.parse(model)))
  if (model === JSON.stringify(props.model)) blind.value = now
}, { immediate: true })

onMounted(() => {
  if (props.focus) area.value.focus({ preventScroll: true })
})

/** {why, name, when, other} of a message that was not sent because of the name it starts with. `other` is a name that
 * works instead. */
const unknown = ref(null)
watch(() => props.draft.text, () => (unknown.value = null))
// Whoever changes the message, the folder or another choice has read why it was not sent.
watch([() => props.draft.text, () => props.draft.pieces.length, () => props.folder, () => props.choices], () => (error.value = ''))

async function send(when = 'now', asText = false) {
  if (busy.value || isEmpty.value) return
  busy.value = true
  error.value = left.value = ''
  unknown.value = null
  await adding
  // Something could not be added in the meantime. The person sees why, and the message does not go out without it.
  if (left.value) return void (busy.value = false)
  const { text, pieces } = props.draft
  // A comment there can change while the message is on its way, and then it goes with the next one.
  const sent = new Map(pieces.map((item) => [item, item.note]))
  try {
    if (!text.trim() && pieces.every(isPicture)) return void (left.value = tp('wordsToo'))
    const old = !asText && props.helpers && oldCommandIn(text)
    if (old) return void (unknown.value = { why: 'commandMoved', name: old, when, other: old })
    const name = asText ? '' : skillIn(text)
    if (name) {
      // It may have been pasted and sent at once.
      await loading
      const command = commandIn(text)
      if (command && !props.helpers) return void (unknown.value = { why: 'commandLater', name, when, other: skillLike(command.role, on.value) ?? others.value.find((one) => one.name.endsWith(`:${command.role}`))?.name })
      if (!command && props.tools && skills.value && !skillFor(text, skills.value)) return void (unknown.value = { why: 'skillUnknown', name, when })
    }
    if (props.flies && when !== 'after') takeOff(box.value, text, { opening: props.flies === 'new', working: props.working })
    await props.submit(props.draft, when)
    // The person may have gone on writing in the meantime.
    props.draft.text = props.draft.text.startsWith(text) ? props.draft.text.slice(text.length) : ''
    props.draft.pieces = props.draft.pieces.filter((p) => !sent.has(p) || sent.get(p) !== p.note)
    lift()
    emit('sent')
  } catch (failed) {
    cancel()
    error.value = failed.message
  } finally {
    busy.value = false
  }
  // The box was not disabled meanwhile, so the person may already be somewhere else.
  if (document.activeElement === document.body) area.value?.focus()
}

// The list for "/".
/** Every skill, also those that are off, or null if nobody knows them. */
const skills = ref(null)
const on = computed(() => (skills.value ?? []).filter((skill) => skill.on))
const chosen = ref(0)
const closed = ref(false)
const focused = ref(false)
const typed = computed(() => /^\/(\S*)$/.exec(props.draft.text)?.[1].toLowerCase())
// The app took this name, so the program's own way of reviewing gets another one. Sent as text, it would be called too.
const others = computed(() => (props.guest === 'claude' ? [{ name: 'claude:review', about: t('toProgram', { program: programOf(props.guest) }) }] : []))
const all = computed(() => choicesOf({
  commands: props.helpers ? COMMANDS.map((name) => ({ name, about: t(`${name}About`) })) : [],
  skills: on.value,
  others: others.value,
}))
const options = computed(() => {
  const word = typed.value
  if (closed.value || word === undefined) return []
  return found(all.value, word)
})
/** Nothing here has this name. Another program may still know it. */
const isNone = computed(() => Boolean(typed.value && props.folder && props.tools) && !closed.value && !options.value.length && !commandIn(props.draft.text))
let loading
watch(() => /^\s*\//.test(props.draft.text) && props.folder, (folder) => {
  if (!folder) return
  // Without an answer there are simply no skills to offer. The message can still be sent as it is.
  loading = ask('extend', 'list', { folder }).then((found) => found.skills, () => null).then((found) => {
    if (folder === props.folder) skills.value = found?.map((skill) => ({ ...skill, about: aboutWithPlace(skill) })) ?? null
  })
}, { immediate: true, flush: 'sync' })
const used = computed(() => skillFor(props.draft.text, skills.value))
watch(() => (props.tools && used.value?.on ? (used.value.needs ?? []).filter((name) => !props.tools.includes(name)) : []), (now) => (needs.value = now), { immediate: true, flush: 'sync' })
const listed = computed(() => focused.value && (options.value.length > 0 || isNone.value))
// Above everything else, because the space around the message box may be cut off.
watch(listed, (on) => popup.value.togglePopover(on), { flush: 'post' })
watch(typed, (now) => {
  chosen.value = 0
  if (now === undefined) closed.value = false
})
watch(chosen, async (n) => {
  await nextTick()
  list.value?.children[n]?.scrollIntoView({ block: 'nearest' })
})

function choose({ name }) {
  props.draft.text = `/${name} `
  area.value.focus()
}
/** Sends the message with the name that works. */
function sendWith({ other, when }) {
  props.draft.text = props.draft.text.trimStart().replace(/^\S+/, () => `/${other}`)
  send(when)
}

function key(event) {
  // While a Korean letter is being put together, Enter finishes the letter.
  if (event.isComposing || event.keyCode === 229) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  if (options.value.length && !event.ctrlKey && !event.shiftKey) {
    const { length } = options.value
    if (step) chosen.value = (chosen.value + step + length) % length
    else if (event.key === 'Enter' || event.key === 'Tab') choose(options.value[chosen.value])
    else if (event.key === 'Escape') closed.value = true
    else return
    return event.preventDefault()
  }
  if (event.key === 'Tab' && offered.value && !event.shiftKey && !event.ctrlKey && !event.altKey && !event.metaKey) return (event.preventDefault(), take())
  if (event.key !== 'Enter' || event.shiftKey || event.altKey) return
  event.preventDefault()
  // An Enter that is still held down was meant for what had the keyboard before.
  if (!event.repeat) send(event.ctrlKey || event.metaKey ? 'after' : 'now')
}

const isLong = (text) => text.length > LONG || linesOf(text) > LINES

function addText(text, title = t('pasted')) {
  const used = props.draft.pieces.reduce((sum, item) => sum + item.text.length, 0)
  if (used + text.length > ROOM) return void (left.value = t('tooLong'))
  const from = t('lines', { count: linesOf(text) })
  // The person chose all of this text, so it is not shortened as other pieces are.
  props.draft.pieces.push({ ...piece({ kind: 'file', title, from }), text })
}

async function addFiles(files) {
  for (const file of files) {
    if (KINDS.includes(file.type)) {
      if (pictures.value >= MOST) left.value = tp('most', { count: MOST })
      else await pictureFrom(file).then((picture) => props.draft.pieces.push(picture), (failed) => (left.value = failed.message))
      continue
    }
    const inside = file.size < 200_000 ? await file.text().catch(() => '\0') : '\0'
    if (inside.includes('\0')) left.value = t('notText', { name: file.name })
    else addText(inside, file.name)
  }
}

function chosenFiles(event) {
  left.value = ''
  add([...event.target.files])
  // So that the same file can be chosen again.
  event.target.value = ''
  area.value.focus()
}

function paste(event) {
  const text = event.clipboardData.getData('text/plain')
  const files = [...event.clipboardData.files]
  // Some programs put a picture of a text next to the text itself.
  if (files.length && !text) {
    event.preventDefault()
    left.value = ''
    return void add(files)
  }
  if (!isLong(text)) return
  event.preventDefault()
  left.value = ''
  addText(text)
}

const canTake = (event) => [DRAG_TYPE, 'text/plain', 'Files'].some((type) => event.dataTransfer?.types.includes(type))

function drag(event) {
  if (!canTake(event)) return
  event.preventDefault()
  event.dataTransfer.dropEffect = 'copy'
  over.value = true
}

// Whoever is under the mouse says so again right after this.
const clear = (event) => {
  if (event.type !== 'dragleave' || !event.relatedTarget) over.value = false
}
const DRAGS = ['dragover', 'dragleave', 'dragend', 'drop']
onMounted(() => DRAGS.forEach((name) => window.addEventListener(name, clear, true)))
onBeforeUnmount(() => DRAGS.forEach((name) => window.removeEventListener(name, clear, true)))

function drop(event) {
  if (!canTake(event)) return
  const item = dropped(event)
  const text = event.dataTransfer.getData('text/plain')
  const files = [...event.dataTransfer.files]
  // Short text falls into the box at the right place by itself.
  if (!item && !files.length && !isLong(text) && event.target === area.value) return
  event.preventDefault()
  left.value = ''
  if (item) {
    const { folder, ...own } = item
    props.draft.pieces.push(own)
    if (folder) pictureFile(folder, own.from).then((file) => file && add([file]), (failed) => (left.value = failed.message))
  } else if (files.length) add(files)
  else if (isLong(text)) addText(text)
  else props.draft.text += text
  area.value?.focus()
}

defineExpose({ drag, drop, send: () => send(), focus: () => area.value?.focus() })
</script>

<template>
  <div class="outside">
    <Banner v-if="error" tone="danger" :text="error"><Button @click="send()">{{ t('again') }}</Button></Banner>
    <Banner v-if="left" tone="warning" :text="left" />
    <Banner v-if="blind" tone="warning" :text="tp('blind')" />
    <Banner v-if="unknown" tone="warning" :text="t(unknown.why, unknown)">
      <Button v-if="unknown.other" @click="sendWith(unknown)">{{ t('sendWith', { name: unknown.other }) }}</Button>
      <Button v-if="!unknown.other || unknown.why === 'commandMoved'" @click="send(unknown.when, true)">{{ t('skillAsText') }}</Button>
    </Banner>
    <Banner v-if="used?.problem" tone="warning" :text="`/${used.name}: ${fromEngine(used.problem)}`" />
    <Banner v-if="needs.length" :text="t(begun ? 'needsLater' : 'needsNew', { name: used.name, tools: extrasIn(needs) })"><Button v-if="begun" @click="emit('anew')">{{ t('newChat') }}</Button></Banner>
    <div ref="popup" popover="manual" class="options" :style="`position-anchor: --${id}`">
      <template v-if="listed">
        <p class="caption muted">{{ t(helpers ? 'commands' : 'skills') }}</p>
        <div v-if="options.length" :id="`${id}-list`" ref="list" role="listbox" :aria-label="t(helpers ? 'commands' : 'skills')">
          <button v-for="(option, n) in options" :id="`${id}-row-${n}`" :key="option.name" type="button" class="row" role="option" tabindex="-1" :aria-selected="n === chosen" @mousedown.prevent @click="choose(option)">
            <span class="name">/{{ option.name }}</span><span class="clip muted">{{ option.about }}</span>
          </button>
        </div>
        <p v-else class="caption">{{ t('noSkills') }}</p>
      </template>
    </div>
    <div ref="box" class="box" :class="{ over }" :style="`anchor-name: --${id}`" @dragover.stop="drag" @drop.stop="drop" @mousedown.self.prevent="area.focus()">
      <Pieces v-if="draft.pieces.length" class="pieces" change :pieces="draft.pieces" @remove="(gone) => (draft.pieces = draft.pieces.filter((p) => p.id !== gone))" />
      <div class="line">
        <Button kind="quiet" :icon="Plus" :label="tp('attach')" @click="file.click()" />
        <input ref="file" type="file" hidden multiple @change="chosenFiles" />
        <!-- v-model would wait until a Korean letter is finished. -->
        <textarea
          ref="area"
          rows="1"
          :value="draft.text"
          :placeholder="over ? t('dropHere') : offered || place || t('write')"
          :aria-label="t('message')"
          :aria-describedby="offered ? `${id}-take` : null"
          :aria-controls="listed && options.length ? `${id}-list` : null"
          :aria-activedescendant="listed && options.length ? `${id}-row-${chosen}` : null"
          @input="draft.text = $event.target.value"
          @focus="focused = true"
          @blur="focused = false"
          @keydown="key"
          @paste="paste"
        />
        <div class="send">
          <Button v-if="offered" kind="quiet" :title="t('take')" tabindex="-1" @click="take"><kbd class="muted" aria-hidden="true">Tab</kbd><span :id="`${id}-take`" class="unseen">{{ t('take') }}</span></Button>
          <slot name="buttons" />
          <template v-if="working && !isEmpty">
            <Button :title="t('afterAbout')" :disabled="busy" @click="send('after')">{{ t('after') }}</Button>
            <Button kind="primary" :icon="ArrowUp" :label="t('sendNow')" :busy="busy" @click="send()" />
          </template>
          <Button v-else-if="!working" kind="primary" :icon="ArrowUp" :label="sendLabel || t('send')" :busy="busy" :disabled="isEmpty" @click="send()" />
        </div>
      </div>
    </div>
    <div v-if="$slots.tools" class="bar"><slot name="tools" /></div>
  </div>
</template>

<style scoped>
.outside {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

.box {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  border: 0;
  outline: var(--border-thin) solid var(--color-border-control);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-canvas);
  container-type: inline-size;
}

.box:has(textarea:focus-visible) {
  outline: var(--border-thick) solid var(--color-focus);
  outline-offset: -1px;
}

.over {
  outline: var(--border-thick) dashed var(--color-focus);
  outline-offset: -1px;
}

.pieces {
  max-height: 160px;
  padding: var(--space-8) var(--space-8) 0;
  overflow: auto;
}

textarea {
  flex: 1;
  min-width: 0;
  max-height: min(40vh, 320px);
  padding: var(--space-4) var(--space-4);
  border: 0;
  outline: 0;
  background: transparent;
  font: var(--text-reading);
  field-sizing: content;
  resize: none;
}

textarea::placeholder {
  color: var(--color-text-muted);
}

.line {
  display: flex;
  align-items: flex-end;
  gap: var(--space-4);
  padding: var(--space-8);
}

.send,
.bar {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.bar {
  min-width: 0;
}

.options {
  position-area: top span-right;
  position-try-fallbacks: flip-block;
  width: min(480px, anchor-size());
  margin: var(--space-4) 0;
  padding: var(--space-4);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
  color: inherit;
  box-shadow: var(--shadow-overlay);
}

.options > p {
  padding: var(--space-4) var(--space-8);
}

.options > div {
  max-height: 240px;
  overflow: auto;
}

.name {
  flex: none;
  font-weight: var(--weight-medium);
}
</style>
