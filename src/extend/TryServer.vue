<script setup>
// Shows in full what a server starts, starts it when the person agrees, and says what it can do or what went wrong.
import { onUnmounted, ref } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { language, words } from '../words.js'
import ServerCommand from './ServerCommand.vue'

const props = defineProps({ mcp: { type: Object, required: true }, folder: { type: String, required: true } })
const emit = defineEmits(['close', 'changed', 'edit', 'turn-on'])
const t = words({
  en: {
    title: 'Try {name}',
    askProgram: 'Start this program?',
    askAddress: 'Connect to this address?',
    program: 'Novifex starts this program with your rights. It can read and change your files and use the network, and Novifex cannot hold it back. Start it only if you trust where it comes from.',
    address: 'What the model gives to the tools of this server goes to this address, and the model reads what comes back. Connect only if you trust it.',
    where: 'It starts in {folder}.',
    start: 'Start it',
    connect: 'Connect',
    cancel: 'Cancel',
    going: 'Starting. The first time can take up to a minute, because it may have to be downloaded.',
    works: 'It works and has {n} tools.',
    none: 'It works, but it has no tools.',
    room: 'All of them would take about {n} tokens of every request. Novifex keeps them out and lets the model look them up.',
    failed: 'It does not work.',
    output: 'What it printed',
    again: 'Try again',
    edit: 'Change it',
    close: 'Close',
    turnOn: 'Turn it on',
  },
  ko: {
    title: '{name} 시험',
    askProgram: '이 프로그램을 실행할까요?',
    askAddress: '이 주소에 연결할까요?',
    program: '이 프로그램은 내 권한으로 실행됩니다. 내 파일을 읽고 고치거나 네트워크를 쓸 수 있고, Novifex가 막지 못합니다. 믿을 수 있는 곳에서 받았을 때만 실행하세요.',
    address: '모델이 이 서버의 도구에 넘기는 내용이 이 주소로 나가고, 돌아온 내용을 모델이 읽습니다. 믿을 수 있을 때만 연결하세요.',
    where: '{folder}에서 실행됩니다.',
    start: '실행',
    connect: '연결',
    cancel: '취소',
    going: '시작하는 중입니다. 처음에는 내려받느라 1분까지 걸릴 수 있습니다.',
    works: '잘 됩니다. 도구가 {n}개 있습니다.',
    none: '잘 되지만 도구가 없습니다.',
    room: '모두 실으면 요청마다 약 {n}토큰이 듭니다. Novifex는 싣지 않고, 모델이 필요할 때 찾아보게 합니다.',
    failed: '되지 않습니다.',
    output: '출력한 내용',
    again: '다시 시도',
    edit: '고치기',
    close: '닫기',
    turnOn: '켜기',
  },
})
const name = props.mcp.server.name
const isAddress = !!props.mcp.server.url
/** "ask", "going", "works" or "failed". */
const phase = ref(props.mcp.known ? 'going' : 'ask')
const tools = ref([])
const why = ref('')
const number = (n) => n.toLocaleString(language.value)
let gone = false

async function start() {
  phase.value = 'going'
  try {
    tools.value = await ask('extend', 'try_mcp', { name, folder: props.folder })
    phase.value = 'works'
  } catch (error) {
    // The output has its own place below.
    why.value = fromEngine(error.said.split('\nThe end of its output:')[0])
    phase.value = 'failed'
  }
  if (!gone) emit('changed')
}
if (props.mcp.known) start()
// Closing the dialog also ends a start that hangs.
onUnmounted(() => {
  gone = true
  if (phase.value === 'going') ask('extend', 'end_mcp', { name }).catch(() => {})
})
</script>

<template>
  <Dialog wide :title="phase === 'ask' ? t(isAddress ? 'askAddress' : 'askProgram') : t('title', { name })" @close="emit('close')">
    <Banner v-if="phase === 'ask'" tone="warning" :text="t(isAddress ? 'address' : 'program')" />
    <Banner v-else-if="phase === 'works'" tone="success" :text="tools.length ? t('works', { n: tools.length }) : t('none')" />
    <Banner v-else-if="phase === 'failed'" tone="danger" :text="`${t('failed')} ${why}`" />
    <ServerCommand v-if="phase !== 'works'" :server="mcp.server" />
    <p v-if="phase === 'ask' && !isAddress && folder" class="muted path">{{ t('where', { folder }) }}</p>
    <p v-if="phase === 'going'" role="status">{{ t('going') }}</p>
    <template v-if="phase === 'works' && tools.length">
      <ul tabindex="0">
        <li v-for="tool in tools" :key="tool.name">
          <code>{{ tool.name }}</code>
          <p class="muted">{{ tool.about }}</p>
        </li>
      </ul>
      <p class="muted">{{ t('room', { n: number(tools.reduce((sum, tool) => sum + tool.size, 0)) }) }}</p>
    </template>
    <template v-if="phase === 'failed' && mcp.output">
      <h3>{{ t('output') }}</h3>
      <pre tabindex="0">{{ mcp.output }}</pre>
    </template>
    <template #actions>
      <template v-if="phase === 'ask'">
        <Button @click="emit('close')">{{ t('cancel') }}</Button>
        <Button kind="primary" @click="start">{{ t(isAddress ? 'connect' : 'start') }}</Button>
      </template>
      <Button v-else-if="phase === 'going'" @click="emit('close')">{{ t('cancel') }}</Button>
      <template v-else>
        <Button @click="emit('close')">{{ t('close') }}</Button>
        <Button v-if="phase === 'failed' && mcp.from === 'person'" @click="emit('edit')">{{ t('edit') }}</Button>
        <Button v-if="phase === 'failed'" kind="primary" @click="start">{{ t('again') }}</Button>
        <Button v-else-if="!mcp.on" kind="primary" @click="emit('turn-on')">{{ t('turnOn') }}</Button>
      </template>
    </template>
  </Dialog>
</template>

<style scoped>
ul {
  display: grid;
  gap: var(--space-12);
  max-height: 40vh;
  padding-block: var(--space-12);
  overflow: auto;
  border-block: var(--border-thin) solid var(--color-border);
  list-style: none;
}

li p {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
}

.path,
li {
  overflow-wrap: anywhere;
}

pre {
  max-height: 32vh;
  padding: var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
