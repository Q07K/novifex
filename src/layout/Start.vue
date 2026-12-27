<script setup>
// What an empty window shows: how to begin, and the newest chats.
import { Server, Plus } from '../ui/icons.js'
import { computed } from 'vue'
import { panes } from '../panes.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Logo from '../ui/Logo.vue'
import { words } from '../words.js'
import { ended } from './attention.js'
import { open } from './layout.js'
import { ago, forkIn, lookOf } from './states.js'

const t = words({
  en: { title: 'What are we working on?', connect: 'Connect a model', first: 'First, tell Novifex where your model server is.', recent: 'Continue', switch: 'Find a chat or a project', keys: 'Keyboard shortcuts' },
  ko: { title: '무슨 일을 할까요?', connect: '모델 연결하기', first: '먼저 모델 서버의 주소를 알려 주세요.', recent: '이어서 하기', switch: '채팅이나 프로젝트 찾기', keys: '단축키' },
})

const connected = computed(() => state.settings.values.servers?.length > 0)
const recent = computed(() => Object.values(state.cards).filter(({ kind }) => kind === 'main' || kind === 'fork').sort((a, b) => b.changed - a.changed).slice(0, 5).map((card) => ({ card, look: lookOf(card, ended[card.id]) })))
</script>

<template>
  <div id="start" class="start" tabindex="-1">
    <div class="inside">
      <Logo />
      <h1>{{ t('title') }}</h1>
      <p v-if="!connected" class="muted">{{ t('first') }}</p>
      <div class="buttons">
        <Button v-if="!connected" kind="primary" :icon="Server" @click="open({ pane: 'settings', page: 'servers' })">{{ t('connect') }}</Button>
        <Button :kind="connected ? 'primary' : 'plain'" :icon="Plus" @click="open({ pane: 'new' })">{{ panes.new.title({}) }}</Button>
      </div>
      <section v-if="recent.length">
        <h3>{{ t('recent') }}</h3>
        <button v-for="{ card, look } in recent" :key="card.id" type="button" class="row" @click="open({ pane: 'chat', chat: card.id })">
          <component :is="look.icon" :size="16" aria-hidden="true" /><span class="clip">{{ card.title }}</span><span class="muted caption numbers">{{ forkIn(card) }}{{ look.tone ? look.word : ago(card.changed) }}</span>
        </button>
      </section>
      <dl class="muted caption">
        <div v-for="[key, name] in [['Ctrl+N', panes.new.title({})], ['Ctrl+K', t('switch')], ['Ctrl+/', t('keys')]]" :key="key"><dt><kbd>{{ key }}</kbd></dt><dd>{{ name }}</dd></div>
      </dl>
    </div>
  </div>
</template>

<style scoped>
.start {
  display: grid;
  height: 100%;
  overflow: auto;
  padding: var(--space-24);
}

.start:focus-visible {
  outline: none;
}

.inside {
  display: grid;
  gap: var(--space-16);
  width: min(100%, var(--layout-reading));
  margin: auto;
}

p {
  font: var(--text-reading);
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}

section {
  margin-top: var(--space-8);
}

h3 {
  padding: var(--space-4) 0;
}

section .row {
  margin-inline: calc(-1 * var(--space-8));
  width: calc(100% + 2 * var(--space-8));
}

.row:hover {
  background: var(--color-hover);
}

.row > svg,
.row > .caption {
  flex: none;
}

.row > .clip {
  flex: 1;
}

dl {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8) var(--space-24);
  margin: var(--space-8) 0 0;
}

dl > div {
  display: flex;
  gap: var(--space-8);
}

dd {
  margin: 0;
}

kbd {
  font: inherit;
  font-weight: var(--weight-semibold);
}
</style>
