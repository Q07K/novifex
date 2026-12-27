<script setup>
import { FolderOpen } from '../ui/icons.js'
import { onMounted, ref } from 'vue'
import { hello } from '../engine.js'
import { openOutside } from '../host.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import Logo from '../ui/Logo.vue'
import { words } from '../words.js'
import Group from './Group.vue'

const t = words({
  en: {
    version: 'Version',
    version_text: 'Novifex {version}, free software under the Apache License 2.0.',
    source: 'Source code',
    data: 'Your data',
    data_text: 'Settings, chats and notes are ordinary files in this folder. Nothing is sent anywhere except to the model servers you connect, and to what a model asks for and you allow.',
    keys: 'API keys are in settings.json in readable form. Do not share that file.',
    open: 'Show the folder',
    licences: 'Work of others in this app',
    licences_text: 'Novifex is made with these projects, among others. The complete list with every licence is in the folder "licenses" where the app is installed.',
  },
  ko: {
    version: '버전',
    version_text: 'Novifex {version}. Apache License 2.0을 따르는 무료 소프트웨어입니다.',
    source: '소스 코드',
    data: '내 데이터',
    data_text: '설정, 채팅, 메모는 이 폴더에 보통 파일로 저장됩니다. 연결한 모델 서버와, 모델이 요청하고 내가 허용한 곳 말고는 어디에도 보내지 않습니다.',
    keys: 'API 키는 settings.json에 읽을 수 있는 글자로 들어 있습니다. 이 파일은 남에게 주지 마세요.',
    open: '폴더 보기',
    licences: '이 앱에 쓰인 다른 사람들의 작업',
    licences_text: '이 앱은 아래 프로젝트들을 비롯한 여러 작업으로 만들었습니다. 전체 목록과 라이선스는 앱을 설치한 폴더의 "licenses"에 있습니다.',
  },
})
const LICENCES = [
  ['Tauri', 'Apache-2.0, MIT'],
  ['Vue', 'MIT'],
  ['OpenPencil', 'MIT'],
  ['Mermaid', 'MIT'],
  ['Marked', 'MIT'],
  ['Lucide', 'ISC, MIT'],
  ['Pretendard', 'SIL Open Font License 1.1'],
]

const about = ref(null)
onMounted(() => attempt(async () => (about.value = await hello())))
</script>

<template>
  <template v-if="about">
    <Group :title="t('version')">
      <Logo />
      <p>{{ t('version_text', { version: about.engine }) }}</p>
      <div><Button @click="attempt(() => openOutside('https://github.com/Q07K/novifex'))">{{ t('source') }}</Button></div>
    </Group>
    <Group :title="t('data')" :text="t('data_text')">
      <code>{{ about.home }}</code>
      <p>{{ t('keys') }}</p>
      <div><Button :icon="FolderOpen" @click="attempt(() => openOutside(about.home))">{{ t('open') }}</Button></div>
    </Group>
  </template>
  <Group :title="t('licences')" :text="t('licences_text')">
    <ul>
      <li v-for="[name, licence] in LICENCES" :key="name"><span>{{ name }}</span><span class="muted">{{ licence }}</span></li>
    </ul>
  </Group>
</template>

<style scoped>
code {
  padding: var(--space-8) var(--space-12);
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  user-select: text;
}

ul {
  display: grid;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  justify-content: space-between;
  gap: var(--space-16);
  padding: var(--space-8) 0;
  border-bottom: var(--border-thin) solid var(--color-border);
}
</style>
