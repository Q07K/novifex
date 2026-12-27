<script setup>
// The field above the tree. While there are words in it, what they find stands in the place of the tree.
import { FileText, Search, X } from '../ui/icons.js'
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { ask } from '../engine.js'
import { openMenu } from '../layout/menu.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { moveIn } from '../ui/menu-keys.js'
import { actsOn, dragPath, openAlone } from './acts.js'
import { t } from './texts.js'
import { folderOf, nameOf } from './tree.js'

const props = defineProps({ folder: { type: String, required: true }, shown: { type: String, default: '' }, chat: { type: String, default: '' } })
const emit = defineEmits(['show'])

/** As many as the engine finds at most. */
const MOST = 200
const words = ref('')
/** Search in the text of the files, not in their names. */
const inside = ref(false)
/** { files: [{ path, hits }], more, inside }, or null before the first answer. */
const found = shallowRef(null)
const busy = ref(false)
const problem = ref('')
const field = useTemplateRef('field')
const list = useTemplateRef('list')

/** What is asked for, as one text. */
const wish = () => `${inside.value} ${words.value}`
/** The wish that the engine works on, the one that `found` answers, and the one whose first result opens once it is there. */
let [asked, answered, opens] = ['', '', '']
const first = () => list.value?.querySelector('button')
let timer
let turn = 0
async function find() {
  clearTimeout(timer)
  const now = ++turn
  const mine = (asked = wish())
  const isInside = inside.value
  const text = words.value
  if (!text.trim()) return void ((found.value = null), (busy.value = false), (problem.value = ''))
  busy.value = true
  try {
    const { folder } = props
    const answer = await (isInside ? ask('files', 'search', { folder, text }) : ask('files', 'find', { folder, words: text }))
    if (now !== turn) return
    found.value = isInside ? { ...byFile(answer), inside: true } : { files: answer.map((path) => ({ path, hits: [] })), more: answer.length === MOST }
    answered = mine
    problem.value = ''
  } catch (error) {
    if (now === turn) problem.value = error.message
  }
  if (now !== turn) return
  busy.value = false
  asked = ''
  await nextTick()
  if (opens === mine && answered === mine && document.activeElement === field.value) first()?.click()
  opens = ''
}
/** The rows may still be those of the words before. */
function openFirst() {
  if (!on.value) return
  if (answered === wish()) return first()?.click()
  opens = wish()
  if (asked !== opens) find()
}
const byFile = ({ hits, more }) => ({ files: [...Map.groupBy(hits, ({ path }) => path)].map(([path, hits]) => ({ path, hits })), more })
watch([words, inside], () => {
  opens = ''
  clearTimeout(timer)
  timer = setTimeout(find, 200)
})
onBeforeUnmount(() => clearTimeout(timer))

const on = computed(() => Boolean(words.value.trim()))
/** The words before a hit can be long, and the hit itself must be seen. */
const before = ({ text, from }) => {
  const start = text.slice(0, from).trimStart()
  return start.length > 16 ? `…${start.slice(-12)}` : start
}
const itOf = (path) => ({ folder: props.folder, path, isFolder: false, chat: props.chat })
const show = (event, path, line = 0) => (event.ctrlKey ? openAlone(itOf(path)) : emit('show', path, line))

function press(event) {
  // While a Korean letter is being put together, Enter finishes the letter.
  if (event.isComposing) return
  if (event.key === 'Escape' && words.value) words.value = ''
  else if (event.key === 'ArrowDown') first()?.focus()
  else if (event.key === 'Enter') openFirst()
  else return
  event.preventDefault()
  event.stopPropagation()
}
function back(event) {
  if (event.key === 'Escape') {
    event.stopPropagation()
    field.value.focus()
  } else moveIn(event)
}
/** What was found in the other way says nothing about this one. */
function turnOver() {
  inside.value = !inside.value
  found.value = null
  field.value.focus()
}
/** The keyboard goes to the results, if they stand in the place of the tree. */
function comeBack() {
  if (on.value) (list.value?.querySelector('[aria-current="true"]') ?? field.value).focus()
  return on.value
}
defineExpose({ focus: () => field.value.select(), comeBack })
</script>

<template>
  <div class="search">
    <div class="field">
      <Search :size="16" aria-hidden="true" />
      <!-- v-model would wait until a Korean letter is finished. -->
      <input ref="field" class="input" type="text" spellcheck="false" :value="words" :placeholder="t(inside ? 'search' : 'find')" :aria-label="t(inside ? 'search' : 'find')" @input="words = $event.target.value" @keydown="press" />
      <Button v-if="words" class="clear" kind="quiet" size="small" :icon="X" :label="t('clear')" @click="(words = ''), field.focus()" />
      <Button class="inside" kind="quiet" size="small" :title="t('insideHint')" :aria-pressed="inside" @click="turnOver">{{ t('inside') }}</Button>
    </div>
    <div v-show="!on" class="rest"><slot /></div>
    <div v-if="on" class="rest found" :aria-busy="busy">
      <Banner v-if="problem" tone="danger" :text="problem"><Button size="small" @click="find">{{ t('again') }}</Button></Banner>
      <p v-else-if="!found" class="word muted slow" role="status">{{ t('searching') }}</p>
      <p v-else-if="!found.files.length" class="word muted" role="status">{{ t(found.inside ? 'noHit' : 'noFile') }}</p>
      <div v-if="found && !problem" ref="list" role="group" :aria-label="t('results')" @keydown="back">
        <template v-for="{ path, hits } in found.files" :key="path">
          <button type="button" class="row file" :aria-current="path === shown" :title="path" draggable="true" @dragstart="dragPath($event, folder, path)" @click="show($event, path)" @dblclick="openAlone(itOf(path))" @contextmenu="openMenu($event, nameOf(path), actsOn(itOf(path)))">
            <FileText :size="16" aria-hidden="true" /><span class="clip"><span>{{ nameOf(path) }}</span> <span class="muted caption">{{ folderOf(path) }}</span></span>
          </button>
          <button v-for="hit in hits" :key="hit.line" type="button" class="row hit" :aria-label="`${t('line', { n: hit.line })}: ${hit.text.trim()}`" @click="show($event, path, hit.line)">
            <span class="numbers caption muted">{{ hit.line }}</span>
            <span class="clip">{{ before(hit) }}<mark>{{ hit.text.slice(hit.from, hit.to) }}</mark>{{ hit.text.slice(hit.to) }}</span>
          </button>
        </template>
        <p v-if="found.more" class="word muted caption">{{ t(found.inside ? 'cutHits' : 'cutFiles') }}</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.search {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
}

.field {
  position: relative;
  display: flex;
  align-items: center;
  margin: var(--space-8);
}

.field > svg {
  position: absolute;
  inset-inline-start: var(--space-8);
  color: var(--color-text-muted);
  pointer-events: none;
}

.field .input {
  padding-inline: var(--space-32) 80px;
}

.inside,
.clear {
  position: absolute;
  inset-inline-end: var(--space-4);
}

.clear {
  inset-inline-end: 48px;
}

.inside[aria-pressed='true'] {
  --line: var(--color-border-control);
  background: var(--tint-picked);
}

.rest {
  min-height: 0;
}

.found {
  overflow: hidden auto;
  padding: 0 var(--space-8) var(--space-8);
}

.word {
  padding: var(--space-4) var(--space-8);
}

.slow {
  animation: appear var(--duration-normal) 300ms both;
}

@keyframes appear {
  from {
    opacity: 0;
  }
}

.row {
  min-height: 28px;
}

.row:not([aria-current='true']):hover {
  background: var(--color-hover);
}

.row > svg {
  flex: none;
  color: var(--color-text-muted);
}

.hit {
  padding-inline-start: var(--space-12);
}

.hit > .numbers {
  flex: none;
  min-width: var(--space-24);
  text-align: end;
}

mark {
  border-radius: var(--radius-4);
  background: var(--color-text-selection);
  color: var(--color-text);
}
</style>
