<script setup>
import { computed, watch, watchEffect } from 'vue'
import './app-tools.js'
import { fromEngine } from './engine-words.js'
import { kept } from './layout/kept.js'
import './browser/pages.js'
import './canvas/serve.js'
import './design/serve.js'
import './layout/serve.js'
import { readDrafts } from './drafts.js'
import Layout from './layout/Layout.vue'
import Closing from './layout/Closing.vue'
import { begin as beginLayout, first, layout, open } from './layout/layout.js'
import { hasFrame } from './layout/frame.js'
import Notices from './layout/Notices.vue'
import WindowButtons from './layout/WindowButtons.vue'
import { attempt, begin, state } from './store.js'
import Banner from './ui/Banner.vue'
import { language, words } from './words.js'

const t = words({
  en: { broken: 'Nothing can run right now. Close Novifex and start it again. Your chats are saved, but copy what you have not sent yet.' },
  ko: { broken: '지금은 아무 일도 할 수 없습니다. Novifex를 닫고 다시 시작해 주세요. 채팅은 저장되어 있습니다. 아직 보내지 않은 글은 복사해 두세요.' },
})

beginLayout()
begin(() => attempt(readDrafts))
// Without a model server nothing else can be done, so the first start begins with connecting one.
watch(() => state.ready, () => first && !layout.tabs.length && !state.settings.values.servers?.length && open({ pane: 'new' }), { once: true })

// The colours must be right before the engine can tell the settings, so the last choice is kept.
const looks = kept('novifex-looks', { theme: '', language: '' })
const theme = computed(() => (state.ready ? (state.settings.values.screen?.theme ?? '') : looks.theme))
watchEffect(() => (looks.theme = document.documentElement.dataset.theme = theme.value))
watchEffect(() => (looks.language = document.documentElement.lang = language.value))
</script>

<template>
  <div class="app" :class="{ framed: hasFrame }">
    <Banner v-if="state.broken" class="broken" tone="danger" :text="`${t('broken')} (${fromEngine(state.broken)})`" />
    <Layout />
    <Notices />
    <WindowButtons v-if="hasFrame" />
  </div>
  <Closing />
</template>

<style scoped>
.app {
  display: flex;
  flex-direction: column;
  height: 100%;
}

.broken {
  flex: none;
  margin: var(--space-8);
}

/* Below the buttons of the window. */
.framed > .broken {
  margin-top: 40px;
}
</style>
