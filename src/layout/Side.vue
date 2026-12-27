<script setup>
// The list on the left: new chat, what waits for the person, every chat, and the way to the other pages.
import { Keyboard, Search, Plus, X } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { panes } from '../panes.js'
import { keyOf } from '../projects/rules.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Logo from '../ui/Logo.vue'
import { words } from '../words.js'
import { waiting } from './attention.js'
import ChatList from './ChatList.vue'
import { rowsOf } from './chats.js'
import Fold from './Fold.vue'
import { layout, open, side, tabOf } from './layout.js'
import { talkOf } from './same.js'

const t = words({
  en: { nav: 'Chats and pages', search: 'Search chats', clear: 'Clear the search', waiting: 'Waiting for you', chats: 'Chats', none: 'No chats yet.', nothing: 'No chat has these words in its name.', keys: 'Keyboard shortcuts' },
  ko: { nav: '채팅과 화면 목록', search: '채팅 찾기', clear: '찾는 말 지우기', waiting: '나를 기다림', chats: '채팅', none: '아직 채팅이 없습니다.', nothing: '이름에 이 말이 있는 채팅이 없습니다.', keys: '단축키' },
})

const search = ref('')
const opened = computed(() => new Set(layout.tabs.map(({ at }) => talkOf(at))))
const rows = computed(() => rowsOf(state.cards, { open: opened.value, folded: side.folded, search: search.value.trim(), looks: state.settings.values.projects }))
const waits = computed(() => waiting.value.map((card) => ({ kind: 'chat', id: card.id, card, level: 1 })))
const pages = ['evaluate', 'extend', 'settings']
const inUse = computed(() => tabOf(layout.active)?.at.pane)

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
      <button type="button" class="row" title="Ctrl+N" @click="open({ pane: 'new' })"><Plus :size="16" aria-hidden="true" /><span class="clip">{{ panes.new.title({}) }}</span></button>
      <div class="search">
        <Search :size="16" aria-hidden="true" />
        <input v-model="search" class="input" type="text" spellcheck="false" :placeholder="t('search')" :aria-label="t('search')" @keydown.esc="search && ($event.stopPropagation(), (search = ''))" />
        <Button v-if="search" kind="quiet" size="small" :icon="X" :label="t('clear')" @click="search = ''" />
      </div>
    </div>
    <section v-if="waits.length && !search" class="waits">
      <h3>{{ t('waiting') }}<span class="numbers">{{ waits.length }}</span></h3>
      <ChatList flat :rows="waits" :label="t('waiting')" :style="{ height: `${Math.min(waits.length, 5) * 32}px` }" />
    </section>
    <ChatList v-if="rows.length" class="chats" :rows="rows" :label="t('chats')" @fold="fold" />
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

.start > .row {
  font-weight: var(--weight-medium);
}

.search {
  position: relative;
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
