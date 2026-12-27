<script setup>
import { computed } from 'vue'
import { state } from '../store.js'
import { words } from '../words.js'
import Choice from './Choice.vue'
import Group from './Group.vue'
import { save } from './save.js'

const t = words({
  en: { theme: 'Colours', system: 'Same as the system', light: 'Light', dark: 'Dark', language: 'Language', language_text: 'For the app itself. The model answers in the language you write in. Some messages of the engine are only in English.' },
  ko: { theme: '색', system: '시스템 설정 따르기', light: '밝게', dark: '어둡게', language: '언어', language_text: '앱 화면의 언어입니다. 모델은 사용자가 쓰는 언어로 대답합니다. 엔진이 보내는 일부 메시지는 영어로만 나옵니다.' },
})

/** A key of `screen`, where "" stands for the system. Everything else that the screens remember stays. */
const screen = (key) =>
  computed({
    get: () => state.settings.values.screen?.[key] ?? '',
    set(value) {
      const { [key]: _, ...rest } = state.settings.values.screen ?? {}
      save({ screen: value ? { ...rest, [key]: value } : rest })
    },
  })
const theme = screen('theme')
const language = screen('language')
</script>

<template>
  <Group :title="t('theme')">
    <Choice v-model="theme" :label="t('theme')" :options="[{ value: '', label: t('system') }, { value: 'light', label: t('light') }, { value: 'dark', label: t('dark') }]" />
  </Group>
  <Group :title="t('language')" :text="t('language_text')">
    <Choice v-model="language" :label="t('language')" :options="[{ value: '', label: t('system') }, { value: 'en', label: 'English' }, { value: 'ko', label: '한국어' }]" />
  </Group>
</template>
