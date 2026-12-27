<script setup>
// The layers of the page, topmost first. Dragging a row moves the layer, or brings it into a message.
import { LayerTreeItem, LayerTreeRoot } from '@open-pencil/vue/primitives/LayerTree'
import {
  ChevronDown, ChevronRight, Circle, Component, Ellipsis, Eye, EyeOff, Frame, Group, Image, Lock, LockOpen, Minus, PenLine, Plus, Square, Trash2, Type,
} from '../ui/icons.js'
import { computed, nextTick, onUnmounted, ref, useTemplateRef } from 'vue'
import { startDrag } from '../pieces.js'
import { attempt } from '../store.js'
import Menu from '../ui/Menu.vue'
import { layerPiece } from './piece.js'
import { t } from './words.js'
import Select from '../ui/Select.vue'

const props = defineProps({ session: { type: Object, required: true } })
const ICONS = {
  FRAME: Frame, SECTION: Frame, GROUP: Group, TEXT: Type, RECTANGLE: Square, ELLIPSE: Circle, LINE: Minus, COMPONENT: Component,
  COMPONENT_SET: Component, INSTANCE: Component,
}
const { session } = props
const { editor } = session
const { state } = editor
const renaming = ref('')

const pages = computed(() => {
  state.sceneVersion
  return editor.graph.getPages().map(({ id, name }) => ({ id, name }))
})
/** Their page functions leave out the history, and with it undo and saving. */
const onPages = (action) => editor.recordEdit({ label: 'Pages', selection: 'keep' }, action)
const pageItems = computed(() => [
  { label: t('addPage'), icon: Plus, run: () => onPages(() => editor.addPage()) },
  { label: t('renamePage'), run: renamePage },
  { label: t('deletePage'), icon: Trash2, danger: true, disabled: pages.value.length < 2, run: () => onPages(() => editor.deletePage(state.currentPageId)) },
])
const pageName = useTemplateRef('pageName')

async function renamePage() {
  renaming.value = state.currentPageId
  await nextTick()
  pageName.value.select()
}

function namePage({ target }) {
  const id = state.currentPageId
  const name = target.value.trim()
  if (renaming.value === id && name && name !== editor.graph.getNode(id).name) onPages(() => editor.renamePage(id, name))
  renaming.value = ''
}

const iconOf = (node) => (node.image ? Image : ICONS[node.type] ?? PenLine)

/** A layer that is part of the selection takes the others along. */
function drag(event, id) {
  const ids = state.selectedIds.has(id) ? [...state.selectedIds] : [id]
  startDrag(event, layerPiece(session, ids))
  // Within the list, the same drag moves the layer.
  event.dataTransfer.effectAllowed = 'all'
}

const list = useTemplateRef('list')
// Their list keeps the last row that a drag has crossed as its goal, wherever it ends. A layer that is dropped into a
// message must not move in the design. Their listener comes at the start of a drag, so this one runs before it.
let isOutside = false
function whereDropped({ target }) {
  isOutside = !list.value?.contains(target)
  // Only for this event: a chat moves layers in the same way.
  setTimeout(() => (isOutside = false))
}
addEventListener('drop', whereDropped, true)
const { reorderChildWithUndo } = editor
editor.reorderChildWithUndo = (...move) => isOutside || reorderChildWithUndo(...move)
onUnmounted(() => {
  removeEventListener('drop', whereDropped, true)
  editor.reorderChildWithUndo = reorderChildWithUndo
})
const rowOf = (id) => list.value.querySelector(`[data-layer="${CSS.escape(id)}"]`)

async function rename(id) {
  renaming.value = id
  await nextTick()
  rowOf(id)?.querySelector('input')?.select()
}

function named(event, actions, node) {
  const name = event.target.value.trim()
  if (renaming.value === node.id && name && name !== node.name) actions.rename(name)
  if (event.type === 'keydown') nextTick(() => event.target.isConnected || rowOf(node.id)?.focus())
  renaming.value = ''
}

/** The keys of a tree: up and down, in and out, and F2 for a new name. */
function keys(event, rows, actions) {
  if (event.target.matches('input')) return
  const at = rows.findIndex(({ node }) => node.id === event.target.closest('[data-layer]')?.dataset.layer)
  if (at < 0) return
  const { node, level, hasChildren } = rows[at]
  const opened = isOpen(rows, rows[at])
  const move = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key]
  if (move !== undefined) go(rows[move])
  else if (event.key === 'ArrowRight' && hasChildren) opened ? go(rows[at + 1]) : actions.toggleExpand(node.id)
  else if (event.key === 'ArrowLeft') opened ? actions.toggleExpand(node.id) : go(rows.slice(0, at).findLast((row) => row.level < level))
  else if (event.key === 'F2') rename(node.id)
  else return
  event.preventDefault()

  function go(row) {
    if (!row) return
    actions.select(row.node.id, { additive: false, range: event.shiftKey })
    nextTick(() => rowOf(row.node.id)?.focus())
  }
}

const isOpen = (rows, row) => rows[rows.indexOf(row) + 1]?.level > row.level
const focusable = (rows, selected, node) => (rows.some((row) => selected.has(row.node.id)) ? selected.has(node.id) : rows[0].node.id === node.id)
</script>

<template>
  <section ref="list" class="layers" :aria-label="t('layers')">
    <div class="pages">
      <input
        v-if="renaming === state.currentPageId" ref="pageName" class="input" :value="pages.find(({ id }) => id === state.currentPageId)?.name" :aria-label="t('renamePage')"
        @keydown.enter="namePage" @keydown.esc.stop="renaming = ''" @blur="namePage"
      />
      <Select v-else :aria-label="t('page')" :model-value="state.currentPageId" @update:model-value="attempt(() => editor.switchPage($event))">
        <option v-for="page in pages" :key="page.id" :value="page.id">{{ page.name }}</option>
      </Select>
      <Menu :icon="Ellipsis" :label="t('pages')" :items="pageItems" />
    </div>
    <LayerTreeRoot v-slot="{ visibleRows, selectedIds, instruction, instructionTargetId, actions }" :indent-per-level="12">
      <div v-if="visibleRows.length" class="tree" @keydown="keys($event, visibleRows, actions)">
        <LayerTreeItem v-for="row in visibleRows" :key="row.node.id" v-slot="{ node, level, hasChildren, padLeft, isSelected, actions: own }" v-bind="row" @dragstart="drag($event, row.node.id)">
          <div
            class="layer" role="treeitem" :data-layer="node.id" :tabindex="focusable(visibleRows, selectedIds, node) ? 0 : -1" :aria-level="level"
            :aria-selected="isSelected" :aria-expanded="hasChildren ? isOpen(visibleRows, row) : undefined" :class="[{ faint: !node.visible }, instructionTargetId === node.id && instruction?.type]"
            :style="{ paddingInlineStart: padLeft }"
            @click="actions.select(node.id, { additive: $event.ctrlKey, range: $event.shiftKey })" @dblclick="rename(node.id)"
          >
            <button v-if="hasChildren" type="button" class="small" tabindex="-1" :aria-label="t(isOpen(visibleRows, row) ? 'closeLayer' : 'openLayer', node)" @click.stop="own.toggleExpand()">
              <component :is="isOpen(visibleRows, row) ? ChevronDown : ChevronRight" :size="16" />
            </button>
            <span v-else class="small" />
            <component :is="iconOf(node)" class="icon" :size="16" aria-hidden="true" />
            <input
              v-if="renaming === node.id" class="input" :value="node.name" :aria-label="t('rename', node)" @click.stop @dblclick.stop
              @keydown.enter="named($event, own, node)" @keydown.esc.stop="renaming = '', rowOf(node.id)?.focus()" @blur="named($event, own, node)"
            />
            <span v-else class="clip name">{{ node.name }}</span>
            <button type="button" class="small switch" :class="{ on: node.locked }" tabindex="-1" :title="t(node.locked ? 'unlock' : 'lock', node)" :aria-label="t(node.locked ? 'unlock' : 'lock', node)" @click.stop="own.toggleLock()">
              <component :is="node.locked ? Lock : LockOpen" :size="16" />
            </button>
            <button type="button" class="small switch" :class="{ on: !node.visible }" tabindex="-1" :title="t(node.visible ? 'hide' : 'show', node)" :aria-label="t(node.visible ? 'hide' : 'show', node)" @click.stop="own.toggleVisibility()">
              <component :is="node.visible ? Eye : EyeOff" :size="16" />
            </button>
          </div>
        </LayerTreeItem>
      </div>
      <p v-else class="muted none">{{ t('noLayers') }}</p>
    </LayerTreeRoot>
  </section>
</template>

<style scoped>
.pages {
  position: sticky;
  top: 0;
  z-index: 1;
  display: flex;
  gap: var(--space-4);
  padding: var(--space-8);
  background: var(--color-canvas);
}

.pages select {
  min-width: 0;
}

.tree {
  padding: 0 var(--space-4) var(--space-8);
}

.none {
  padding: var(--space-8) var(--space-12);
}

.layer {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--space-4);
  height: 28px;
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
}

.layer:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.layer:hover {
  background: var(--color-hover);
}

.layer[aria-selected='true'] {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}

.layer:focus-visible {
  outline-offset: -2px;
}

.icon {
  flex: none;
  color: var(--color-text-muted);
}

.name {
  flex: 1;
}

.faint .name {
  color: var(--color-text-muted);
  text-decoration: line-through;
}

.layer .input {
  flex: 1;
  height: 24px;
  min-width: 0;
  padding: 0 var(--space-4);
  border-radius: var(--radius-4);
}

.small {
  display: grid;
  flex: none;
  width: 24px;
  height: 24px;
  padding: 0;
  border: var(--border-thin) solid transparent;
  border-radius: var(--radius-4);
  background: transparent;
  place-items: center;
}

button.small:hover {
  background: var(--color-active);
}

.switch {
  display: none;
}

.layer:hover .switch,
.layer:focus .switch,
.switch.on {
  display: grid;
}

/* Where a dragged layer would go. */
.layer.make-child {
  outline: var(--border-thick) solid var(--color-accent);
  outline-offset: -2px;
}

.reorder-above::after,
.reorder-below::after {
  content: '';
  position: absolute;
  inset-inline: 0;
  height: 2px;
  background: var(--color-accent);
}

.reorder-above::after {
  top: 0;
  translate: 0 -1px;
}

.reorder-below::after {
  bottom: 0;
  translate: 0 1px;
}
</style>
