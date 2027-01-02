<script setup>
// A page with everything a person can do while looking at it: sizes, theme, pointing at things, and the checks.
import { ChevronRight, Maximize, MessageCirclePlus, Monitor, Moon, RotateCw, ScanSearch, Smartphone, Tablet, X } from '../ui/icons.js'
import { computed, ref, useTemplateRef, watch } from 'vue'
import Bar from '../comments/Bar.vue'
import { boardOf, pinsOf } from '../comments/board.js'
import { hearKeys } from '../comments/keys.js'
import OnPage from '../comments/OnPage.vue'
import { open } from '../layout/layout.js'
import { addPiece } from '../pieces.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { pointedPiece } from './describe.js'
import Findings from './Findings.vue'
import { partsOf } from './edits.js'
import Pointed from './Pointed.vue'
import Stage from './Stage.vue'
import { view } from './view.js'
import { t } from './texts.js'

const props = defineProps({
  page: { type: String, required: true },
  title: { type: String, required: true },
  /** Says whose comments these are. They outlive the page and this view. */
  name: { type: String, required: true },
  source: { type: String, default: '' },
  findings: { type: Array, default: () => [] },
  checked: Boolean,
  /** Where something is, for the agent. A function of the mark; without one, the whole page. */
  from: { type: Function, required: true },
  chat: { type: String, default: '' },
  folder: { type: String, default: '' },
  /** What is not saved, as in edits.js. The page shows it whenever it loads. */
  changes: { type: Array, default: () => [] },
  next: { type: Number, default: 0 },
  /** As in Stage.vue. */
  go: { type: Function, default: undefined },
})
const emit = defineEmits(['change', 'line', 'said'])

const SIZES = [['full', 0, Maximize], ['phone', 390, Smartphone], ['tablet', 820, Tablet], ['desktop', 1280, Monitor]]
const stage = useTemplateRef('stage')
const scale = ref(1)
const checking = ref(false)
const picking = ref(false)
/** As heard.js gives them: the elements, the pressed place, and the comment whose pin was pressed. */
const picked = ref([])
const over = ref(0)
const spot = ref({ x: 1, y: 0 })
const pin = ref(null)
/** Something that was picked is not in the new page. */
const lost = ref(false)
/** What is picked now comes from the page and not from the person. */
const found = ref(false)
const problems = ref([])
const wide = ref(0)
const added = ref(false)
const board = computed(() => boardOf(`view ${props.folder} ${props.name}`))
/** Plain copies, because the page can only be sent those. As text, so that nothing is sent that did not change. */
const pinsNow = () => JSON.stringify(pinsOf(board.value))
const tellPins = () => stage.value?.tell({ pins: JSON.parse(pinsNow()), scale: view.width ? scale.value : 1 })

const all = computed(() => {
  const own = problems.value.map((text) => ({ level: 'error', rule: 'inPage', line: 0, text }))
  if (wide.value && view.width) own.push({ level: 'error', rule: 'width', line: 0, text: t('wide', { wide: wide.value, width: view.width }) })
  return [...own, ...props.findings]
})
const bad = computed(() => all.value.filter((f) => f.level === 'error').length)

watch(picking, (pick) => {
  stage.value?.tell(pick ? { pick } : { pick, clear: true })
  if (pick) tellPins()
  if (!pick) picked.value = []
  pin.value = null
  lost.value = false
  board.value.told = ''
})
watch([pinsNow, scale, () => view.width], tellPins)
watch(() => props.page, () => {
  problems.value = []
  wide.value = 0
})

const root = useTemplateRef('root')
const show = (one) => stage.value.tell({ change: { mark: one.mark, ...partsOf(one) } })
function change(one) {
  show(one)
  emit('change', one)
}

function hear(message) {
  if (message.loaded) {
    props.changes.forEach(show)
    if (picking.value) {
      tellPins()
      stage.value.tell({ pick: true, find: picked.value.map(({ selector, tag, text, row }) => ({ selector, tag: /^<([\w-]+)/.exec(tag)?.[1] ?? '*', text, row })), pin: pin.value?.id })
    }
  }
  if (message.stopped) picking.value = false
  if (message.picked && picking.value) {
    picked.value = message.picked
    over.value = message.over
    spot.value = message.at
    pin.value = message.pin
    found.value = message.lost !== undefined
    if (message.lost !== undefined || message.picked.length) lost.value = message.lost > 0
  }
  if (message.boxes && picking.value) {
    message.boxes.forEach((box, n) => picked.value[n] && (picked.value[n].box = box))
    pin.value = message.pin
  }
  if (message.wide !== undefined) wide.value = message.wide
  if (message.problem && problems.value.length < 5 && !problems.value.includes(message.problem)) problems.value.push(message.problem)
  emit('said', message)
}

const make = (elements, note) => pointedPiece(elements, props.from(elements[0].mark), note)
/** The box is done. The keyboard comes here, so that Esc and the arrow keys go on. */
function done(message) {
  stage.value.tell(message)
  root.value.focus({ preventScroll: true })
}

function add(item) {
  addPiece(props.chat || 'new', item)
  added.value = true
}
const goChat = () => open(props.chat ? { pane: 'chat', chat: props.chat } : { pane: 'new', folder: props.folder }, { where: 'side' })

defineExpose({ again: () => stage.value.again(), tell: (message) => stage.value.tell(message) })

const KEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' }
hearKeys(root, (event) => {
  if (!picking.value || event.target.matches('input, textarea, select') || event.target.closest('[role=dialog]')) return
  if (event.key === 'Escape') picking.value = false
  else if (KEYS[event.key]) stage.value.tell({ go: KEYS[event.key] })
  else return
  event.preventDefault()
})
</script>

<template>
  <div ref="root" class="viewer" tabindex="-1">
    <div class="bar" role="toolbar" :aria-label="t('preview')">
      <div role="group" :aria-label="t('sizes')">
        <Button v-for="[name, width, icon] in SIZES" :key="name" kind="quiet" class="toggle" :icon="icon" :label="t(name)" :aria-pressed="view.width === width" @click="view.width = width" />
      </div>
      <Button kind="quiet" class="toggle" :icon="Moon" :label="t('dark')" :aria-pressed="view.dark" @click="view.dark = !view.dark" />
      <Button kind="quiet" :icon="RotateCw" :label="t('reload')" @click="stage.again()" />
      <span v-if="view.width" class="now caption muted numbers">{{ view.width }} px{{ scale < 1 ? ` · ${Math.round(scale * 100)}%` : '' }}</span>
      <span class="space" />
      <Button kind="quiet" class="toggle" :icon="ScanSearch" :aria-pressed="checking" @click="checking = !checking"><span class="word">{{ t('findings') }}</span><Badge v-if="all.length" :tone="bad ? 'danger' : 'info'">{{ all.length }}</Badge></Button>
      <Button kind="quiet" class="toggle" :icon="MessageCirclePlus" :label="t('pick')" :aria-pressed="picking" @click="picking = !picking" />
    </div>
    <div class="body" :class="{ open: checking }">
      <div class="page">
        <div class="paper">
          <Stage ref="stage" v-model:scale="scale" :page="page" :title="title" :dark="view.dark" :width="view.width" :go="go" @said="hear">
            <template #default="{ place, room }">
              <OnPage
                v-if="picking && (picked.length || pin)" :board="board" :picked="picked" :at="spot" :left="over" :pin="pin" :place="place" :room="room" :own="chat" :folder="folder" :make="make" :found="found"
                @step="stage.tell({ go: $event })" @close="done({ clear: true })" @posted="done({ hold: $event })" @waits="done({ clear: true })"
              >
                <details v-if="next && picked.length === 1" class="fold">
                  <summary><ChevronRight :size="16" aria-hidden="true" />{{ t('change') }}</summary>
                  <Pointed :picked="picked" :source="source" :changes="changes" :next="next" @change="change" />
                </details>
              </OnPage>
            </template>
          </Stage>
        </div>
        <Bar v-if="picking" class="under" :board="board" :lost="lost" :own="chat" :folder="folder" @stop="picking = false" @open="stage.tell({ open: $event })" />
      </div>
      <aside v-if="checking" :aria-label="t('findings')">
        <header>
          <h2>{{ t('findings') }}</h2>
          <Button kind="quiet" :icon="X" :label="t('close')" @click="checking = false" />
        </header>
        <div class="inside">
          <Banner v-if="added" tone="success" :text="t('added')"><Button size="small" @click="goChat">{{ t('goChat') }}</Button></Banner>
          <Findings :findings="all" :checked="checked" :from="from()" @add="add" @line="emit('line', $event)" />
        </div>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.viewer {
  container-type: size;
  height: 100%;
  outline: none;
}

.bar {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  height: var(--control-large);
  padding: 0 var(--space-12);
  overflow: auto hidden;
  scrollbar-width: none;
}

.bar [role='group'] {
  display: flex;
  gap: var(--space-4);
}

.space {
  flex: 1;
}

.toggle[aria-pressed='true'] {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}

.body {
  display: grid;
  height: calc(100% - var(--control-large));
  grid-template-columns: minmax(0, 1fr);
}

.open {
  grid-template-columns: minmax(0, 1fr) 320px;
}

.page {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  min-height: 0;
  margin-inline: var(--space-16);
}

.open > .page {
  margin-inline-end: 0;
}

.paper:last-child {
  margin-block-end: var(--space-16);
}

.page > .under {
  border: 0;
  box-shadow: none;
}

aside {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  min-height: 0;
}

header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-8) var(--space-8) 0 var(--space-16);
}

.inside {
  display: grid;
  align-content: start;
  gap: var(--space-12);
  grid-template-columns: minmax(0, 1fr);
  padding: var(--space-8) var(--space-16) var(--space-16);
  overflow: auto;
}

@container (max-width: 640px) {
  .now {
    display: none;
  }

  .open {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
  }

  .open > .page {
    margin-inline-end: var(--space-16);
  }

  .open .paper {
    margin-block-end: 0;
  }
}

/* Its icon and its number are enough then. Screen readers still get the word. */
@container (max-width: 420px) {
  .word {
    width: 0;
    margin-inline-end: calc(-1 * var(--space-8));
    overflow: hidden;
  }
}
</style>
