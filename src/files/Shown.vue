<script setup>
// The file that is open, in the way that fits what it is.
import { FileQuestionMark, FileX, FolderOpen, MessageSquare, PenTool } from '../ui/icons.js'
import { computed, useTemplateRef, watch } from 'vue'
import { inApp, openOutside } from '../host.js'
import { open } from '../layout/layout.js'
import { keyOf } from '../layout/same.js'
import { addPiece, draftOf, piece } from '../pieces.js'
import { attempt } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import { boxFor, showBox } from './acts.js'
import Code from './Code.vue'
import { pictureUrl, svgUrl } from './content.js'
import { sizeText } from './kinds.js'
import { asRange, findLines, linesOf } from './lines.js'
import Page from './Page.vue'
import Picture from './Picture.vue'
import Player from './Player.vue'
import { t } from './texts.js'
import { fullPath, nameOf } from './tree.js'

const props = defineProps({
  folder: { type: String, required: true },
  /** As files.rs has it. */
  content: { type: Object, required: true },
  /** See kinds.js. */
  kind: { type: String, required: true },
  /** An SVG that is only shown as text, because drawing it would block the app. */
  heavy: Boolean,
  /** It lies on a sheet of its own, beside the tree. */
  paper: Boolean,
  /** Show the text of what could be drawn. */
  source: Boolean,
  wrap: Boolean,
  goal: { type: Object, default: null },
  chat: { type: String, default: '' },
  gone: Boolean,
})
const emit = defineEmits(['show'])
const writing = defineModel('writing', { type: Object, default: null })

const text = computed(() => props.content.what.text?.text ?? '')
const isCode = computed(() => props.kind === 'text' || (props.source && Boolean(props.content.what.text)))

// Comments are pieces in the message box of the chat, so they go with the next message.
const box = computed(() => boxFor(props.chat, props.folder))
const isHere = ({ lines }) => lines && keyOf(lines.folder, lines.path) === keyOf(props.folder, props.content.path)
const pieces = computed(() => draftOf(box.value).pieces.filter(isHere))
const comments = computed(() => pieces.value.map(({ id, note, text, lines }) => ({ ...lines, id, note, text })))
const named = (path, first, last) => ({ title: `${nameOf(path)} ${last > first ? `${first}–${last}` : first}`, from: asRange(path, first, last) })
// Others may have come above the lines meanwhile, and the model looks for them by their number.
watch([() => props.content, () => pieces.value.length], () => {
  if (!pieces.value.length) return
  const now = linesOf(text.value)
  for (const item of pieces.value) {
    const first = findLines(now, item.lines)
    if (!first || first === item.lines.first) continue
    const last = first + item.lines.last - item.lines.first
    Object.assign(item.lines, { first, last })
    Object.assign(item, named(props.content.path, first, last))
  }
}, { immediate: true })
function add({ id, note, text, first, last, head, tail }) {
  const old = pieces.value.find((item) => item.id === id)
  if (old) return void (old.note = note)
  const { path } = props.content
  addPiece(box.value, { ...piece({ kind: 'file', ...named(path, first, last), text, note }), lines: { folder: props.folder, path, first, last, head, tail } })
}
const drop = (id) => (draftOf(box.value).pieces = draftOf(box.value).pieces.filter((item) => item.id !== id))

const openIn = (pane) => open({ pane, folder: props.folder, path: props.content.path, chat: props.chat || undefined })
const outside = () => attempt(() => openOutside(fullPath(props.folder, props.content.path)))
const code = useTemplateRef('code')
defineExpose({ find: () => code.value?.find(), findNext: (by) => code.value?.findNext(by), focus: () => code.value?.focus() })
</script>

<template>
  <div class="shown">
    <div class="words">
      <Banner v-if="gone" tone="warning" :text="t('gone')" />
      <Banner v-if="heavy" tone="warning" :text="t('heavySvg')" />
      <Banner v-if="content.what.text?.cut" tone="info" :text="`${t('cut')} (${sizeText(content.size)})`"><Button v-if="inApp" size="small" @click="outside">{{ t('explorer') }}</Button></Banner>
    </div>
    <div v-if="isCode || ['picture', 'media', 'svg', 'markdown', 'html'].includes(kind)" class="content" :class="{ paper }">
      <Code v-if="isCode" ref="code" :key="content.path" v-model:writing="writing" :path="content.path" :place="keyOf(folder, content.path)" :text="text" :wrap="wrap" :goal="goal" :comments="comments" @add="add" @drop="drop" />
      <Picture v-else-if="kind === 'picture'" :url="pictureUrl(content)" :path="content.path" :size="content.size" />
      <Player v-else-if="kind === 'media'" :folder="folder" :content="content"><Button v-if="inApp" :icon="FolderOpen" @click="outside">{{ t('explorer') }}</Button></Player>
      <Picture v-else-if="kind === 'svg'" :url="svgUrl(text)" :svg="text" :path="content.path" :size="content.size" />
      <Page v-else :key="content.path" :folder="folder" :path="content.path" :text="text" :kind="kind" @show="(path) => emit('show', path)" />
    </div>
    <Empty v-else-if="kind === 'design'" :icon="PenTool" :title="t('design')" :text="t('designText')"><Button :icon="PenTool" @click="openIn('canvas')">{{ t('openCanvas') }}</Button></Empty>
    <Empty v-else :icon="gone ? FileX : FileQuestionMark" :title="t('other')" :text="`${nameOf(content.path)} · ${sizeText(content.size)}`"><Button v-if="inApp" :icon="FolderOpen" @click="outside">{{ t('explorer') }}</Button></Empty>
    <div v-if="comments.length" class="collected" role="status">
      <MessageSquare :size="16" aria-hidden="true" />
      <span class="clip">{{ comments.length === 1 ? t('oneComment') : t('comments', { n: comments.length }) }}</span>
      <Button size="small" kind="quiet" @click="showBox(box, folder)">{{ t('goChat') }}</Button>
    </div>
  </div>
</template>

<style scoped>
.shown {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  min-height: 0;
}

.words > * {
  margin: var(--space-8) var(--space-16) var(--space-8) var(--start);
}

.content {
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  min-height: 0;
}

.paper {
  margin: 0 var(--space-16) var(--space-16) var(--start);
}

/* What stands under the sheet starts where it does. */
.paper:has(+ .collected) {
  margin-block-end: 0;
}

.paper + .collected {
  margin-inline: var(--start) var(--space-16);
}

.shown > :nth-child(2) {
  grid-row: 2;
}

.collected {
  display: flex;
  grid-row: 3;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-large);
  padding: 0 var(--space-8) 0 var(--space-16);
}

.content:not(.paper) + .collected {
  box-shadow: inset 0 var(--border-thin) 0 var(--color-border);
}

@media (forced-colors: active) {
  .collected {
    border-block-start: var(--border-thin) solid;
  }
}

.collected > svg {
  flex: none;
}

.collected .clip {
  flex: 1;
}
</style>
