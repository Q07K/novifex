<script setup>
// The only thing in the window of a second start while the first program still lives, see alone.rs. There is no engine yet,
// so the language and the colours are those of the last time.
import { closeNow } from '../host.js'
import { state } from '../store.js'
import { TASKS } from '../system.js'
import Button from '../ui/Button.vue'
import { language, words } from '../words.js'
import { kept } from './kept.js'

const t = words({
  en: {
    title: 'Novifex is already running',
    text: 'It does not answer yet. It is still starting, or it is finishing work from before it was closed, for example putting files back. This window waits for it and goes on by itself, because two programs must not change the same files.',
    stuck: `If that never ends, end everything named Novifex in ${TASKS.en} and start it again. It then shows which files are not back yet.`,
    cancel: 'Do not wait',
  },
  ko: {
    title: 'Novifex가 이미 켜져 있습니다',
    text: '아직 답이 없습니다. 켜지는 중이거나, 닫기 전에 하던 일(예: 파일 되돌리기)을 마무리하고 있습니다. 끝나면 저절로 이어집니다. 두 프로그램이 같은 파일을 함께 고치면 안 되므로 그때까지 기다립니다.',
    stuck: `끝나지 않으면 ${TASKS.ko}에서 Novifex를 모두 끝내고 다시 시작하세요. 그러면 아직 되돌리지 못한 파일을 알려 줍니다.`,
    cancel: '기다리지 않기',
  },
})
const looks = kept('novifex-looks', { theme: '', language: '' })
state.settings.values = { screen: looks }
document.documentElement.dataset.theme = looks.theme
document.documentElement.lang = language.value
</script>

<template>
  <main role="status">
    <h1>{{ t('title') }}</h1>
    <p>{{ t('text') }}</p>
    <p class="muted">{{ t('stuck') }}</p>
    <Button @click="closeNow">{{ t('cancel') }}</Button>
  </main>
</template>

<style scoped>
main {
  display: grid;
  gap: var(--space-16);
  align-content: center;
  justify-items: start;
  height: 100%;
  padding: var(--space-24);
}
</style>
