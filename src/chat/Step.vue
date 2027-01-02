<script setup>
// One line of work: a thought or a tool call. It opens to show everything about it.
import { Ban, Bot, ChevronRight, CircleDashed, CirclePause, CircleSlash, CircleStop, FilePen, FileText, FolderTree, ListTodo, OctagonX, Search, SquareTerminal, Wrench } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { resultFromEngine } from '../engine-words.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Detail from './Detail.vue'
import Dots from './Dots.vue'
import { useFile } from './file-of.js'
import { webAddress } from './markdown.js'
import { piecesOf } from './pictures.js'
import Pictures from './Pictures.vue'
import { helperTitle, plainTitle, stateOf, valuesOf } from './rows.js'
import { isInWork } from './status.js'
import { linesSoFar, nameOf, t, titleOf, toolName } from './texts.js'

const props = defineProps({
  part: { type: Object, required: true },
  /** The chat works on this right now. */
  busy: Boolean,
})
const chat = inject('chat')
const { time } = inject('now')
const icons = { read: FileText, list: FolderTree, search: Search, write: FilePen, edit: FilePen, run: SquareTerminal, todo: ListTodo, helper: Bot }

const call = computed(() => props.part.call)
const values = computed(() => (call.value ? valuesOf(call.value) : {}))
const at = computed(() => stateOf(props.part, isInWork(chat.view.value.card)))
const title = computed(() => {
  if (props.part.kind === 'thinking') return [t(at.value === 'running' ? 'thinking' : 'thought'), props.part.text.trim().split('\n').at(at.value === 'running' ? -1 : 0)]
  return call.value ? titleOf(call.value, props.part.answer) : [t('preparing', { tool: toolName(props.part.tool) }), props.part.path]
})
const result = computed(() => resultFromEngine(props.part.answer.text, { tool: call.value.tool, ok: props.part.answer.ok }))
const output = computed(() => (props.part.answer || !call.value ? '' : (chat.view.value.output[call.value.id] ?? '')))
/** What the tool saw. The model got the same. */
const pictures = computed(() => piecesOf(props.part.answer?.pictures).map((piece, n) => ({ ...piece, id: `picture-${n}` })))
const key = computed(() => (call.value ? `call-${call.value.id}` : props.part.key))
const open = computed(() => chat.opened.has(key.value))

const signed = (text, sign) => (text ? String(text).replace(/\n$/, '').split('\n').map((line) => `${sign} ${line}\n`).join('') : '')
const input = computed(() => {
  const { tool, arguments: raw } = call.value
  const v = values.value
  if (tool === 'run' && typeof v.command === 'string') return v.command
  if (tool === 'edit' && v.old) return `${signed(v.old, '-')}${signed(v.new, '+')}`.trimEnd()
  if (tool === 'write' && typeof v.content === 'string') return signed(v.content, '+').trimEnd()
  if (tool === 'helper' && typeof v.task === 'string') return v.task
  return Object.keys(v).length ? JSON.stringify(v, null, 2) : raw
})
const isDiff = computed(() => ['edit', 'write'].includes(call.value?.tool))
/** Reading a file needs no more words than the line itself has. */
const isPlain = computed(() => ['read', 'list'].includes(call.value?.tool) && Object.keys(values.value).length < 2)

/** The file that it is about, if it is there. */
const { file } = useFile(() => (['read', 'write', 'edit'].includes(call.value?.tool) && at.value === 'done' && values.value.path) || '')

/** Other panes that show more about this step. */
const links = computed(() => {
  if (!call.value) return []
  const { tool } = call.value
  const { path, url, name } = values.value
  const card = chat.view.value.card
  const all = []
  const link = (label, to) => all.push({ label, to })
  if (isDiff.value && path && at.value === 'done') {
    link(t('changes'), { pane: 'review', chat: chat.id, path })
    if (/\.html?$/i.test(path)) link(t('preview'), { pane: 'preview', folder: card.folder, path, chat: chat.id })
  }
  if (file.value) link(t('openFile'), { pane: 'files', folder: card.folder, path: file.value.path, line: Number(values.value.from) || 0, chat: chat.id })
  if (/\.fig$/i.test(path ?? '')) link(t('openCanvas'), { pane: 'canvas', folder: card.folder, path, chat: chat.id })
  if (webAddress(url ?? '')) link(t('openBrowser'), { pane: 'browser', url: webAddress(url), chat: chat.id })
  if (/artifact/.test(tool) && name) link(t('results'), { pane: 'artifacts', chat: chat.id, name })
  if (tool === 'helper') {
    const wanted = helperTitle(values.value.role, values.value.task)
    const helper = Object.values(state.cards).filter((c) => c.parent === chat.id && plainTitle(c.title) === wanted).sort((a, b) => b.changed - a.changed)[0]
    if (helper) link(t('openHelper'), { pane: 'chat', chat: helper.id })
  }
  return all
})
</script>

<template>
  <div v-if="part.kind === 'thinking'" class="step">
    <button type="button" class="thinking" :class="{ full: open }" :aria-expanded="open" @click="chat.toggle(key)"><span class="unseen">{{ t(at === 'running' ? 'thinking' : 'thought') }} </span>{{ open ? part.text.trim() : part.text.trim().split('\n').slice(at === 'running' ? -3 : 0).join('\n') }}</button>
  </div>
  <div v-else class="step">
    <div class="line">
      <button type="button" class="row" :disabled="part.kind === 'asked'" :aria-expanded="part.kind === 'asked' ? null : open" @click="chat.toggle(key)">
        <component :is="icons[call?.tool ?? part.tool] ?? Wrench" :size="16" aria-hidden="true" />
        <span class="name" :class="{ clip: !title[1] }" :title="title[1] ? null : title[0]">{{ title[0] }}</span>
        <span class="clip code" :title="title[1]">{{ title[1] }}</span>
        <Dots v-if="busy" />
        <!-- These change all the time, which nobody wants to hear. -->
        <span v-if="busy" class="state numbers" aria-live="off">{{ time }}</span>
        <span v-if="part.lines" class="state numbers" aria-live="off">{{ linesSoFar(part.lines) }}</span>
        <span v-if="at === 'failed'" class="state failed"><OctagonX :size="16" aria-hidden="true" />{{ t('failed') }}</span>
        <span v-else-if="at === 'denied'" class="state"><Ban :size="16" aria-hidden="true" />{{ t('denied') }}</span>
        <span v-else-if="at === 'stopped'" class="state"><CirclePause :size="16" aria-hidden="true" />{{ t('stopped') }}</span>
        <span v-else-if="at === 'skipped'" class="state"><CircleSlash :size="16" aria-hidden="true" />{{ t('skipped') }}</span>
        <span v-else-if="at === 'unknown'" class="state"><CircleDashed :size="16" aria-hidden="true" />{{ t('unknown') }}</span>
        <span v-else-if="at === 'behind'" class="state"><CircleStop :size="16" aria-hidden="true" />{{ t('behind') }}</span>
        <span v-else class="unseen">{{ t(at) }}</span>
        <ChevronRight v-if="part.kind !== 'asked'" class="chevron" :class="{ open }" :size="16" aria-hidden="true" />
      </button>
      <Button v-for="{ label, to } in links" :key="label" class="link" kind="quiet" size="small" @click="chat.show(to)">{{ label }}</Button>
    </div>
    <div v-if="open" class="more">
      <Detail v-if="part.kind === 'thinking'" class="thought" :text="part.text.trim()" />
      <template v-else-if="call">
        <Detail v-if="!isPlain" :text="input" :diff="isDiff" :aria-label="t('input')" />
        <Pictures v-if="pictures.length" :pictures="pictures" />
        <Detail v-if="part.answer" :text="result" :aria-label="t('result')" />
        <Detail v-else-if="output" :text="output" :aria-label="t('output')" />
        <p v-else class="muted caption">{{ t('noResult') }}</p>
      </template>
    </div>
    <pre v-else-if="output" class="tail" :aria-label="`${t('output')}: ${nameOf(title[1])}`">{{ output.trimEnd().split('\n').slice(-4).join('\n') }}</pre>
  </div>
</template>

<style scoped>
.thinking:not(:focus-visible) {
  outline: var(--border-thin) solid transparent;
  outline-offset: calc(-1 * var(--border-thin));
}

.thinking {
  display: -webkit-box;
  width: 100%;
  overflow: hidden;
  padding: var(--space-4) var(--space-8);
  border: 0;
  background: none;
  color: var(--color-text-muted);
  font: inherit;
  text-align: start;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}

.thinking.full {
  display: block;
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.row {
  flex: 1;
  min-width: 0;
}

.row > * {
  flex: none;
}

.row > .clip {
  flex: 0 1 auto;
}

.row:disabled {
  background: transparent;
}

.code {
  font: var(--text-code);
}

.link {
  margin-inline-end: var(--space-4);
}

.state {
  display: inline-flex;
  align-items: center;
  gap: var(--space-4);
  color: var(--color-text-muted);
  font: var(--text-caption);
  white-space: nowrap;
}

.state.failed {
  color: var(--color-danger);
}

.state.failed > svg {
  color: var(--color-danger-mark);
}

.chevron {
  margin-inline-start: auto;
  color: var(--color-text-muted);
  transition: rotate var(--duration-fast) var(--ease-out);
}

.open {
  rotate: 90deg;
}

.more {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  padding: var(--space-4) var(--space-8) var(--space-8) var(--space-32);
}

.thought {
  background: transparent;
  color: var(--color-text-muted);
  font: var(--text-reading);
  max-width: var(--layout-reading);
  padding: 0;
}

.tail {
  overflow: hidden;
  padding: 0 var(--space-8) var(--space-8) var(--space-32);
  color: var(--color-text-muted);
  text-overflow: ellipsis;
}
</style>
