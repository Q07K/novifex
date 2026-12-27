<script setup>
// What a finished turn left in the folder: what can be looked at as cards, all other files as one line.
import { ChevronRight, FileDiff } from '../ui/icons.js'
import { computed, inject, onBeforeUnmount, shallowRef, watchEffect } from 'vue'
import { ask, on } from '../engine.js'
import { useKnown } from '../files/known.js'
import Button from '../ui/Button.vue'
import { byCommands, kindOf, ofTurn } from './made.js'
import ShownCard from './ShownCard.vue'
import { t } from './texts.js'

const props = defineProps({ row: { type: Object, required: true } })
const chat = inject('chat')
const folder = computed(() => chat.view.value.card.folder)
const known = computed(() => (folder.value ? useKnown(folder.value) : null))
const files = (paths) => paths.map((path) => known.value?.of(path)).filter((file) => file && !file.folder)
const idOf = (line) => `${chat.id}-${line}`
const MOST = 6

// Commands do not say what they write. The engine sees which files they changed since the chat began. For an older turn, a
// later one may have changed them again, so what was found then stays.
const id = idOf(props.row.line)
const all = shallowRef(byCommands.get(id)?.all)
async function look() {
  const found = props.row.last && (await ask('work', 'changes', { chat: chat.id }).catch(() => null))
  if (!found || !props.row.last) return
  const paths = found.filter(({ command, kind }) => command && kind !== 'removed').map(({ path }) => path)
  // What the person accepts leaves that list, but it was made here all the same.
  all.value = [...new Set([...(all.value ?? []), ...paths])]
}
look()
onBeforeUnmount(on('changed', (event) => event.chat === chat.id && look()))
const others = computed(() => (props.row.last ? ofTurn(files(all.value ?? []), props.row, byCommands.get(idOf(props.row.before))?.all, byCommands.get(id)?.own) : files(byCommands.get(id)?.own ?? [])))
watchEffect(() => props.row.last && all.value && byCommands.set(id, { all: all.value, own: others.value.map(({ path }) => path) }))

/** {path, kind} of each file that is still there, once. */
const made = computed(() => {
  const shown = files(props.row.pictures).map(({ path }) => path)
  const paths = [...files(props.row.files), ...others.value].map(({ path }) => path)
  return [...new Set(paths)].filter((path) => !shown.includes(path)).map((path) => ({ path, kind: kindOf(path) }))
})
const cards = computed(() => made.value.filter(({ kind }) => kind))
const rest = computed(() => made.value.length - cards.value.length)
const open = computed(() => chat.opened.has(props.row.key))
/** Pictures need more height than the others, so they come first and have their own rows. */
const groups = computed(() => {
  const pictures = cards.value.filter(({ kind }) => kind === 'picture')
  const papers = cards.value.filter(({ kind }) => kind !== 'picture')
  if (open.value) return [pictures, papers]
  return [pictures.slice(0, MOST), papers.slice(0, Math.max(0, MOST - pictures.length))]
})
</script>

<template>
  <section v-if="made.length" class="made" :aria-label="t('made')">
    <template v-for="(group, n) in groups" :key="n">
      <ul v-if="group.length">
        <li v-for="{ path, kind } in group" :key="path"><ShownCard :path="path" :kind="kind" /></li>
      </ul>
    </template>
    <div v-if="rest || cards.length > MOST" class="more">
      <Button v-if="cards.length > MOST" size="small" :aria-expanded="open" @click="chat.toggle(row.key)">{{ t(open ? 'showLess' : 'madeAll', { n: cards.length }) }}</Button>
      <Button v-if="rest" kind="quiet" size="small" :icon="FileDiff" @click="chat.show({ pane: 'review', chat: chat.id })">{{ t(cards.length ? 'madeMore' : 'madeRest', { n: rest }) }}<ChevronRight :size="16" aria-hidden="true" /></Button>
    </div>
  </section>
</template>

<style scoped>
.made {
  display: grid;
  gap: var(--space-8);
  padding-bottom: var(--space-4);
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(176px, 100%), 1fr));
  gap: var(--space-8);
  margin: 0;
  padding: 0;
  list-style: none;
}

.more {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}
</style>
