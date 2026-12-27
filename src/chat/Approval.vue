<script setup>
// The model wants to do something that only the person may allow. The card never takes the focus, and it ignores
// presses right after it appears, because they were meant for what was there before.
import { MessageSquareText, TriangleAlert } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, useTemplateRef } from 'vue'
import { ask } from '../engine.js'
import { coverFromEngine, fromEngine, titleFromEngine } from '../engine-words.js'
import { notice, state } from '../store.js'
import Button from '../ui/Button.vue'
import { endOf, hasMarks } from './detail.js'
import Detail from './Detail.vue'
import { valuesOf } from './rows.js'
import { linesOf } from './said.js'
import { t } from './texts.js'

const props = defineProps({ question: { type: Object, required: true }, place: { type: String, default: '' }, foreign: Boolean })
const id = useId()
const noting = ref(false)
const note = ref('')
const input = useTemplateRef('input')
const error = ref('')
const sent = ref(false)
let since = 0

/** Whether the text needs more room than it has. */
const tooLong = ref(false)
const box = useTemplateRef('box')
const watcher = new ResizeObserver(() => {
  const { scrollHeight, clientHeight } = box.value.$el
  tooLong.value = scrollHeight > clientHeight + 1
})
onMounted(() => {
  since = Date.now()
  watcher.observe(box.value.$el)
})
onBeforeUnmount(() => watcher.disconnect())

const title = computed(() => {
  const { tool } = props.question
  // Another program can ask about several things at once.
  const isMany = / and \d+ more$/.test(props.question.title)
  const known = { run: 'askRun', read: 'askRead', list: 'askLook', search: 'askLook', write: 'askWrite', edit: 'askWrite' }
  return !isMany && Object.hasOwn(known, tool) ? t(known[tool]) : t('askTool', { tool: titleFromEngine(props.question.title) || tool })
})
/** For looking at something only the place matters. */
const detail = computed(() => {
  const { tool, detail } = props.question
  if (tool === 'settings') return fromEngine(detail)
  // The command itself must be seen as it is.
  if (tool === 'run') return detail.replace(/(?<=\n\n)It wants to type into it:(?=\n)/, (line) => fromEngine(line))
  if (tool === 'edit') return detail.replace(/(?<=^.*\n)In all places of the file:(?=\n)/, (line) => fromEngine(line))
  if (tool.startsWith('mcp_')) return detail.replace(/^(Program|Address|Tool):/gm, (_, label) => `${t(label)}:`)
  return ['read', 'list', 'search'].includes(tool) ? String(valuesOf({ arguments: detail }).path ?? detail) : detail
})
/** The engine gives a reason for each thing the call touches, so the same one can come several times. */
const why = computed(() => [...new Set(fromEngine(props.question.why).split(/(?<=\.) /))].join(' '))

/** A note that is there already is shown as it was and as it will be. */
const isDiff = computed(() => props.question.tool === 'edit' || (props.question.tool === 'remember' && !props.question.title.startsWith('Remember ')))
const covers = computed(() => props.question.always.map(coverFromEngine).join(', '))

async function decide(verdict) {
  if (sent.value || Date.now() - since < 400) return
  sent.value = true
  try {
    await ask('chat', 'decide', { ask: props.question.id, verdict, note: note.value.trim() })
    if (verdict === 'always') notice(t('alwaysDone', { what: covers.value }), 'hint')
  } catch (failed) {
    error.value = failed.message
    sent.value = false
  }
}

async function startNote() {
  noting.value = true
  await nextTick()
  input.value.focus()
}

function key(event) {
  if (event.isComposing || event.keyCode === 229) return
  if (event.key === 'Enter') decide('no')
  else if (event.key === 'Escape') noting.value = false
  else return
  event.preventDefault()
}
</script>

<template>
  <section class="approval" role="group" :aria-labelledby="id">
    <div class="head">
      <TriangleAlert :size="16" aria-hidden="true" />
      <h3 :id="id" aria-live="assertive">{{ title }}</h3>
      <span v-if="place" class="caption muted numbers">{{ place }}</span>
    </div>
    <p v-if="foreign" class="caption muted">{{ t('asker', { title: state.cards[question.chat]?.title }) }}</p>
    <Detail ref="box" class="detail" :text="detail" :diff="isDiff" />
    <template v-if="tooLong">
      <p class="why">{{ t('notAll', { lines: linesOf(detail), letters: detail.length }) }}</p>
      <Detail class="detail" :text="endOf(detail)" :diff="isDiff" />
    </template>
    <p v-if="hasMarks(title + detail + why)" class="why">{{ t('marks') }}</p>
    <p class="muted why">{{ [t('whereIs', { folder: question.folder }), why].filter(Boolean).join(' · ') }}</p>
    <p v-if="question.always.length" :id="`${id}-always`" class="muted why">{{ t('alwaysAbout', { what: covers }) }}</p>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <div v-if="noting" class="actions">
      <input ref="input" v-model="note" class="input" :aria-label="t('denyNote')" :placeholder="t('notePlaceDeny')" @keydown="key" />
      <Button @click="noting = false">{{ t('cancel') }}</Button>
      <Button kind="primary" :disabled="sent || !note.trim()" @click="decide('no')">{{ t('denySend') }}</Button>
    </div>
    <div v-else class="actions">
      <Button kind="quiet" class="first" :icon="MessageSquareText" :title="t('denyNote')" :aria-label="t('denyNote')" :disabled="sent" @click="startNote"><span>{{ t('denyNote') }}</span></Button>
      <div class="main">
        <Button :disabled="sent" @click="decide('no')">{{ t('deny') }}</Button>
        <Button v-if="question.always.length" :disabled="sent" :aria-describedby="`${id}-always`" @click="decide('always')">{{ t('always') }}</Button>
        <Button kind="primary" :disabled="sent" @click="decide('once')">{{ t(question.always.length ? 'once' : 'allow') }}</Button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.approval {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  padding: var(--space-16);
  border: 0;
  --line: var(--color-border-control);
  border-radius: var(--radius-12);
  background: var(--color-raised);
  container-type: inline-size;
}

.approval:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

/* The question can be longer than its place. */
.approval > .actions {
  position: sticky;
  bottom: 0;
  margin-block: calc(-1 * var(--space-8));
  padding-block: var(--space-8);
  background: var(--color-raised);
}

@container (width < 460px) {
  .first span {
    display: none;
  }
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.head > svg {
  flex: none;
  color: var(--color-warning-mark);
}

h3 {
  flex: 1;
  font: var(--text-heading);
}

.detail {
  max-height: 24vh;
}

/* A question about many files must not push the buttons away. */
.why {
  max-height: 96px;
  overflow: auto;
  overflow-wrap: anywhere;
}

.error {
  color: var(--color-danger);
}

.actions,
.main {
  display: flex;
  /* No answer may ever be out of sight. */
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-8);
}

.main {
  flex: 1;
}

.first {
  margin-inline: calc(-1 * var(--space-12)) auto;
  color: var(--color-text-muted);
}

.input {
  flex: 1;
  width: auto;
  min-width: 160px;
}
</style>
