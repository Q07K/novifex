<script setup>
// Shows Markdown of a model. While the text grows, only its last block is drawn again.
import { h, shallowRef, watch } from 'vue'
import CodeBlock from './CodeBlock.vue'
import Colour from './Colour.vue'
import FileLink from './FileLink.vue'
import { toBlocks, toNodes } from './markdown.js'
import OutLink from './OutLink.vue'
import ShownPicture from './ShownPicture.vue'

const props = defineProps({
  text: { type: String, required: true },
  /** Its end is still to come, or never came. Otherwise, a block of code that nobody closed ends with the text. */
  unfinished: Boolean,
})
const code = ({ text, language, open }) => h(CodeBlock, { text, language, open: open && props.unfinished })
code.props = ['text', 'language', 'open']
const parts = { code, link: OutLink, path: FileLink, picture: ShownPicture, colour: Colour }
const Block = ({ block }) => toNodes(block, parts)
Block.props = ['block']

const now = shallowRef(toBlocks(props.text))
watch(() => props.text, (text) => (now.value = toBlocks(text, now.value)))
</script>

<template>
  <div class="markdown"><Block v-for="(block, n) in now.blocks" :key="n" :block="block" /></div>
</template>

<style scoped>
.markdown {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-12);
  font: var(--text-reading);
  overflow-wrap: anywhere;
}

/* The content comes from a render function, so the marks of scoped styles are missing on it. */
.markdown :deep(:is(p, ul, ol, blockquote, h3, h4, h5, h6)) {
  max-width: var(--layout-reading);
}

.markdown :deep(:is(h3, h4, h5, h6)) {
  margin: 0;
  font: var(--text-ui);
  font-weight: var(--weight-semibold);
}

.markdown :deep(:is(.depth-1, .depth-2)) {
  font: var(--text-heading);
}

.markdown :deep(:is(h3, h4, h5, h6):not(:first-child)) {
  margin-top: var(--space-8);
}

.markdown :deep(:is(ul, ol)) {
  padding-inline-start: var(--space-24);
}

.markdown :deep(li + li),
.markdown :deep(li > * + *) {
  margin-top: var(--space-4);
}

.markdown :deep(li.task) {
  list-style: none;
}

.markdown :deep(li input) {
  margin: 0 var(--space-8) 0 calc(-1 * var(--space-24));
  vertical-align: middle;
}

.markdown :deep(.address) {
  word-break: normal;
}

/* Slanted letters do not suit Korean. */
.markdown :deep(em) {
  font-style: normal;
  font-weight: var(--weight-medium);
}

.markdown :deep(strong) {
  font-weight: var(--weight-semibold);
}

.markdown :deep(:not(pre) > code) {
  padding: var(--space-2) var(--space-4);
  border-radius: var(--radius-4);
  background: var(--color-inset);
}

.markdown :deep(blockquote) {
  display: grid;
  gap: var(--space-8);
  margin: 0;
  padding-inline-start: var(--space-12);
  border-inline-start: var(--border-thick) solid var(--color-border-control);
  color: var(--color-text-muted);
}

.markdown :deep(.raw) {
  white-space: pre-wrap;
}

.markdown :deep(hr) {
  width: 100%;
  height: 1px;
  margin: var(--space-4) 0;
  border: 0;
  background: var(--color-border);
}

.markdown :deep(.table) {
  overflow-x: auto;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
  justify-self: start;
  max-width: 100%;
}

.markdown :deep(table) {
  border-collapse: collapse;
  font: var(--text-ui);
}

.markdown :deep(:is(th, td)) {
  min-width: 64px;
  max-width: var(--layout-reading);
  padding: var(--space-8) var(--space-12);
  text-align: start;
  vertical-align: top;
}

.markdown :deep(th) {
  background: var(--color-surface);
  font-weight: var(--weight-medium);
}

.markdown :deep(tr + tr td),
.markdown :deep(tbody tr:first-child td) {
  border-top: var(--border-thin) solid var(--color-border);
}

.markdown :deep(.center) {
  text-align: center;
}

.markdown :deep(.right) {
  text-align: end;
}
</style>
