<script setup>
// Goes to any tab, chat, project or page by a few letters of its name.
import { computed, nextTick, onMounted, ref, useId, useTemplateRef, watch } from 'vue'
import { panes } from '../panes.js'
import { iconOf } from '../projects/icons.js'
import { projectOf, projects } from '../projects/projects.js'
import { state } from '../store.js'
import Dialog from '../ui/Dialog.vue'
import { words } from '../words.js'
import { ended } from './attention.js'
import { holds } from './chats.js'
import { faceOf } from './face.js'
import { homeOf, layout, open, show } from './layout.js'
import { ago, forkIn, lookOf } from './states.js'

const t = words({
  en: { title: 'Go to', search: 'Name of a chat, a project or a page', nothing: 'Nothing has these words in its name.', tab: 'Open tab', start: 'New chat in {name}', help: 'Enter opens it, Ctrl+Enter opens it to the side.' },
  ko: { title: '바로 가기', search: '채팅, 프로젝트, 화면의 이름', nothing: '이름에 이 말이 있는 것이 없습니다.', tab: '열린 탭', start: '{name}에서 새 채팅', help: 'Enter를 누르면 열리고, Ctrl+Enter를 누르면 옆에 열립니다.' },
})
const MOST = 50

const id = useId()
const search = ref('')
const current = ref(0)
const list = useTemplateRef('list')
const input = useTemplateRef('input')
onMounted(() => input.value.focus())

const all = computed(() => {
  const cards = Object.values(state.cards).filter((card) => card.kind !== 'test').sort((a, b) => b.changed - a.changed)
  const tabs = layout.tabs.filter((tab) => tab.id !== layout.active)
  const shown = new Set(tabs.filter(({ at }) => at.pane === 'chat').map(({ at }) => at.chat))
  const chat = (card) => ({ key: card.id, icon: lookOf(card, ended[card.id]).icon, title: card.title, more: `${forkIn(card)}${[projectOf({ chat: card.id })?.name, ago(card.changed)].filter(Boolean).join(' · ')}`, at: { pane: 'chat', chat: card.id } })
  return [
    ...tabs.map((tab) => {
      const { icon, title, name, whose } = faceOf(tab)
      return { key: tab.id, icon, title: name, short: title, whose, more: [whose, t('tab')].filter(Boolean).join(' · '), at: tab.at, tab: tab.id }
    }),
    ...cards.filter((card) => !shown.has(card.id)).map(chat),
    ...[...projects.value.values()].filter(({ folder }) => folder).map(({ folder, name, icon }) => ({ key: folder, icon: iconOf(icon), title: t('start', { name }), more: folder, at: { pane: 'new', folder } })),
    ...['new', 'evaluate', 'extend', 'settings'].map((name) => ({ key: name, icon: panes[name].icon, title: panes[name].title({}), more: '', at: { pane: name } })),
  ]
})
/** Names that start with the search come first, also after the project of a tab. Otherwise the order stays: tabs, newest chats, projects, pages. */
const found = computed(() => {
  const text = search.value.trim()
  if (!text) return all.value.slice(0, MOST)
  const start = ({ title, short = title }) => ([title, short].some((name) => name.toLowerCase().startsWith(text.toLowerCase())) ? 0 : 1)
  return all.value.filter(({ title, whose = '' }) => holds(`${title} ${whose}`, text)).sort((a, b) => start(a) - start(b)).slice(0, MOST)
})
watch(search, () => (current.value = 0))
watch(current, async (n) => {
  await nextTick()
  list.value?.children[n]?.scrollIntoView({ block: 'nearest' })
})

function use(item, where) {
  layout.dialog = null
  if (item.tab && where === 'here' && homeOf(item.tab)) return show(item.tab)
  open(item.at, { where })
}

function press(event) {
  if (event.isComposing) return
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key]
  const count = found.value.length
  if (step && count) current.value = (current.value + step + count) % count
  else if (event.key === 'Enter' && count) use(found.value[current.value], event.ctrlKey ? 'side' : 'here')
  else return
  event.preventDefault()
}
</script>

<template>
  <Dialog :title="t('title')" @close="layout.dialog = null">
    <input
      ref="input"
      v-model="search"
      class="input"
      type="text"
      spellcheck="false"
      role="combobox"
      aria-expanded="true"
      :aria-controls="id"
      :aria-activedescendant="found.length ? `${id}-row-${current}` : null"
      :aria-label="t('search')"
      :placeholder="t('search')"
      @keydown="press"
    />
    <div v-if="found.length" :id="id" ref="list" class="list" role="listbox" :aria-label="t('title')">
      <div v-for="(item, n) in found" :id="`${id}-row-${n}`" :key="item.key" class="row" role="option" :aria-selected="n === current" @mousemove="current = n" @click="use(item, $event.ctrlKey ? 'side' : 'here')">
        <component :is="item.icon" :size="16" aria-hidden="true" /><span class="clip">{{ item.title }}</span><span class="clip muted caption">{{ item.more }}</span>
      </div>
    </div>
    <p v-else class="muted list" role="status">{{ t('nothing') }}</p>
    <p class="muted caption">{{ t('help') }}</p>
  </Dialog>
</template>

<style scoped>
/* It keeps its height, so that the dialog does not jump while typing. */
.list {
  height: min(320px, calc(100vh - 280px));
  overflow: auto;
}

.row {
  cursor: default;
}

.row > svg {
  flex: none;
}

/* The path of a folder is long, but the name says more. */
.row > .clip {
  flex: none;
  max-width: 75%;
}

.row > .caption {
  flex: 0 1 auto;
  margin-inline-start: auto;
}
</style>
