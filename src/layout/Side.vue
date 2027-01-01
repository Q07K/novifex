<script setup>
// The list on the left: new chat, new project, what waits for the person, every chat, and the way to the other pages.
import { ArrowUpDown, FolderPlus, Keyboard, Search, Plus, X } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { pickFolder } from '../host.js'
import { panes } from '../panes.js'
import { changeLook, projectAt } from '../projects/projects.js'
import { keyOf } from '../projects/rules.js'
import { attempt, state } from '../store.js'
import Button from '../ui/Button.vue'
import Logo from '../ui/Logo.vue'
import Menu from '../ui/Menu.vue'
import { words } from '../words.js'
import { waiting } from './attention.js'
import ChatList from './ChatList.vue'
import { rowsOf, sorts } from './chats.js'
import Fold from './Fold.vue'
import { layout, open, side, tabOf } from './layout.js'
import { talkOf } from './same.js'

const t = words({
  en: { nav: 'Chats and pages', project: 'New project', search: 'Search chats', clear: 'Clear the search', sort: 'Sort chats', changed: 'Last update', created: 'Date created', name: 'Name', falling: 'Descending', rising: 'Ascending', waiting: 'Waiting for you', chats: 'Chats', none: 'No chats yet.', nothing: 'No chat has these words in its name.', keys: 'Keyboard shortcuts' },
  ko: { nav: '채팅과 화면 목록', project: '새 프로젝트', search: '채팅 찾기', clear: '찾는 말 지우기', sort: '채팅 정렬', changed: '마지막 업데이트', created: '생성 날짜', name: '이름', falling: '내림차순', rising: '오름차순', waiting: '나를 기다림', chats: '채팅', none: '아직 채팅이 없습니다.', nothing: '이름에 이 말이 있는 채팅이 없습니다.', keys: '단축키' },
})

const search = ref('')
const opened = computed(() => new Set(layout.tabs.map(({ at }) => talkOf(at))))
const rows = computed(() => rowsOf(state.cards, { open: opened.value, folded: side.folded, search: search.value.trim(), sort: side.sort, rising: side.rising, looks: state.settings.values.projects }))
const waits = computed(() => waiting.value.map((card) => ({ kind: 'chat', id: card.id, card, level: 1 })))
const pages = ['evaluate', 'extend', 'settings']
const inUse = computed(() => tabOf(layout.active)?.at.pane)

/** A folder becomes a project of the list, and its first chat can begin. For a folder that is there already, only that. */
const addProject = () => attempt(async () => {
  const picked = await pickFolder()
  if (!picked) return
  // A copy belongs to the project it was made from.
  const { folder, kept } = projectAt(picked)
  if (!kept) await changeLook(folder, { kept: true })
  open({ pane: 'new', folder })
})

/** Dates begin with the newest and names with A, until the person turns it around. */
const order = computed(() => [
  ...sorts.map((sort) => ({ label: t(sort), checked: side.sort === sort, run: () => side.sort === sort || Object.assign(side, { sort, rising: sort === 'name' }) })),
  null,
  ...[false, true].map((rising) => ({ label: t(rising ? 'rising' : 'falling'), checked: side.rising === rising, run: () => (side.rising = rising) })),
])

function fold(folder) {
  // The same folder can be written in several ways.
  const others = side.folded.filter((other) => keyOf(other) !== keyOf(folder))
  side.folded = others.length < side.folded.length ? others : [...others, folder]
}
</script>

<template>
  <nav :aria-label="t('nav')">
    <header data-bar><Fold v-if="layout.narrow" class="start-of-row" /><Logo small /></header>
    <div class="start">
      <div>
        <button type="button" class="row" title="Ctrl+N" @click="open({ pane: 'new' })"><Plus :size="16" aria-hidden="true" /><span class="clip">{{ panes.new.title({}) }}</span></button>
        <button type="button" class="row" @click="addProject"><FolderPlus :size="16" aria-hidden="true" /><span class="clip">{{ t('project') }}</span></button>
      </div>
      <div class="find">
        <div class="search">
          <Search :size="16" aria-hidden="true" />
          <input v-model="search" class="input" type="text" spellcheck="false" :placeholder="t('search')" :aria-label="t('search')" @keydown.esc="search && ($event.stopPropagation(), (search = ''))" />
          <Button v-if="search" kind="quiet" size="small" :icon="X" :label="t('clear')" @click="search = ''" />
        </div>
        <Menu :label="t('sort')" :icon="ArrowUpDown" :items="order" />
      </div>
    </div>
    <section v-if="waits.length && !search" class="waits">
      <h3>{{ t('waiting') }}<span class="numbers">{{ waits.length }}</span></h3>
      <ChatList flat :rows="waits" :label="t('waiting')" :style="{ height: `${Math.min(waits.length, 5) * 32}px` }" />
    </section>
    <ChatList v-if="rows.length" class="chats" :rows="rows" :label="t('chats')" :movable="!search.trim()" @fold="fold" />
    <p v-else class="muted empty" role="status">{{ state.ready ? t(search ? 'nothing' : 'none') : '' }}</p>
    <footer>
      <button v-for="name in pages" :key="name" type="button" class="row" :aria-current="inUse === name" @click="open({ pane: name })">
        <component :is="panes[name].icon" :size="16" aria-hidden="true" /><span class="clip">{{ panes[name].title({}) }}</span>
      </button>
      <button type="button" class="row" title="Ctrl+/" @click="layout.dialog = { name: 'keys' }"><Keyboard :size="16" aria-hidden="true" /><span class="clip">{{ t('keys') }}</span></button>
    </footer>
  </nav>
</template>

<style scoped>
nav {
  display: flex;
  flex-direction: column;
  overflow: hidden auto;
  min-width: 0;
  height: 100%;
  background: var(--color-surface);
}

nav > * {
  flex: none;
}

/* In one row with the tabs. */
header {
  display: flex;
  align-items: center;
  height: 40px;
  padding: 0 var(--space-16);
}

/* In the same place as beside the tabs, and as high as there. */
.start-of-row {
  align-self: stretch;
  margin-inline-start: calc(-1 * var(--space-16));
}

.start {
  display: grid;
  gap: var(--space-8);
  padding: var(--space-4) var(--space-8) var(--space-8);
}

.start .row {
  font-weight: var(--weight-medium);
}

.find {
  display: flex;
  align-items: center;
  gap: var(--space-4);
}

.search {
  position: relative;
  flex: 1;
  min-width: 0;
}

.search > svg {
  position: absolute;
  top: var(--space-8);
  left: var(--space-8);
  color: var(--color-text-muted);
  pointer-events: none;
}

.search .input {
  padding-inline: var(--space-32);
}

.search > button {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
}

.waits {
  padding-bottom: var(--space-8);
  margin-bottom: var(--space-8);
  border-bottom: var(--border-thin) solid var(--color-border);
}

h3 {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-4) var(--space-16);
}

.chats,
.empty {
  flex: 1;
}

/* In a low window the whole list scrolls, or no chat would be left to see. */
nav > .chats {
  min-height: 128px;
}

.empty {
  padding: var(--space-8) var(--space-16);
}

footer {
  padding: var(--space-8);
  border-top: var(--border-thin) solid var(--color-border);
}

.row > svg {
  flex: none;
}
</style>
