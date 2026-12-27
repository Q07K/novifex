<script setup>
// MCP servers: adding, trying, turning on and off, and what went wrong.
import { CircleStop, Copy, Ellipsis, OctagonX, Pencil, Plug, Plus, ScrollText, Trash2 } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { attempt } from '../store.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import { words } from '../words.js'
import Item from './Item.vue'
import { joinLine } from './mcp-text.js'
import ServerForm from './ServerForm.vue'
import TryServer from './TryServer.vue'

const props = defineProps({
  servers: { type: Array, required: true },
  /** Also those that the search hides. */
  all: { type: Array, required: true },
  folder: { type: String, required: true },
  searching: Boolean,
})
const emit = defineEmits(['turn', 'changed'])
const t = words({
  en: {
    intro: 'An MCP server gives the model tools of other programs. However many servers are on, the model gets two small tools and looks up the rest when it needs it. You are asked before it uses one, unless you allowed that before.',
    add: 'Add a server',
    empty: 'No MCP servers yet',
    nothing: 'Nothing fits',
    nothingText: 'No server has these words in its name or command.',
    on: 'On',
    running: 'Connected',
    problem: 'Problem',
    new: 'Never started',
    person: 'Added by you',
    plugin: 'From the plugin {name}',
    try: 'Try',
    more: 'More for {name}',
    edit: 'Change',
    copy: 'Make my own copy',
    output: 'Show its last output',
    end: 'Stop it now',
    remove: 'Remove',
    removeTitle: 'Remove {name}?',
    removeText: 'Its command and the values you saved for it go away. You cannot get them back.',
    cancel: 'Cancel',
    close: 'Close',
    outputTitle: 'Last output of {name}',
  },
  ko: {
    intro: 'MCP 서버는 다른 프로그램의 도구를 모델이 쓰게 해 줍니다. 서버를 몇 개 켜든 모델은 작은 도구 두 개만 받고, 나머지는 필요할 때 찾아봅니다. 미리 허용하지 않았다면 쓰기 전에 먼저 묻습니다.',
    add: '서버 추가',
    empty: '아직 MCP 서버가 없습니다',
    nothing: '맞는 것이 없습니다',
    nothingText: '이름이나 명령에 이 낱말이 있는 서버가 없습니다.',
    on: '사용',
    running: '연결됨',
    problem: '문제',
    new: '실행한 적 없음',
    person: '내가 추가함',
    plugin: '플러그인 {name}에서 옴',
    try: '시험',
    more: '{name} 더 보기',
    edit: '고치기',
    copy: '내 것으로 복사',
    output: '마지막 출력 보기',
    end: '지금 멈추기',
    remove: '지우기',
    removeTitle: '{name} 서버를 지울까요?',
    removeText: '명령과 저장한 값이 사라지고, 되돌릴 수 없습니다.',
    cancel: '취소',
    close: '닫기',
    outputTitle: '{name}의 마지막 출력',
  },
})
const form = ref(null)
const trying = ref('')
const removing = ref('')
const printed = ref(null)
const tried = computed(() => props.all.find((mcp) => mcp.server.name === trying.value))
const isMine = (mcp) => mcp.from === 'person'
const lineOf = ({ server }) => server.url ?? joinLine([server.command, ...(server.args ?? [])])

const menuOf = (mcp) => [
  isMine(mcp)
    ? { label: t('edit'), icon: Pencil, run: () => (form.value = { server: mcp.server, change: true }) }
    : { label: t('copy'), icon: Copy, run: () => (form.value = { server: { ...mcp.server, name: mcp.server.name.split(':').at(-1) } }) },
  { label: t('output'), icon: ScrollText, disabled: !mcp.output, run: () => (printed.value = mcp) },
  { label: t('end'), icon: CircleStop, disabled: !mcp.running, run: () => act('end_mcp', mcp.server.name) },
  ...(isMine(mcp) ? [null, { label: t('remove'), icon: Trash2, danger: true, run: () => (removing.value = mcp.server.name) }] : []),
]

async function act(what, name) {
  removing.value = ''
  await attempt(() => ask('extend', what, { name }))
  emit('changed')
}

/** What nobody has seen yet is shown and tried first. */
function turn(mcp, on) {
  if (on && !mcp.known) trying.value = mcp.server.name
  else emit('turn', 'mcp', mcp.server.name, on)
}

function saved(names) {
  form.value = null
  emit('changed')
  if (names.length === 1) trying.value = names[0]
}

function edit(mcp) {
  trying.value = ''
  form.value = { server: mcp.server, change: true }
}
</script>

<template>
  <div class="mcp">
    <template v-if="all.length">
      <p class="muted intro">{{ t('intro') }}</p>
      <div><Button :icon="Plus" @click="form = {}">{{ t('add') }}</Button></div>
    </template>
    <Empty v-if="!all.length" :icon="Plug" :title="t('empty')" :text="t('intro')"><Button :icon="Plus" @click="form = {}">{{ t('add') }}</Button></Empty>
    <Empty v-else-if="searching && !servers.length" :icon="Plug" :title="t('nothing')" :text="t('nothingText')" />
    <ul v-else>
      <Item v-for="mcp in servers" :key="mcp.server.name">
        <template #title>
          <h3>{{ mcp.server.name }}</h3>
          <Badge v-if="mcp.running" tone="info" :icon="Plug">{{ t('running') }}</Badge>
          <Badge v-if="mcp.problem" tone="danger" :icon="OctagonX">{{ t('problem') }}</Badge>
          <Badge v-else-if="!mcp.known">{{ t('new') }}</Badge>
        </template>
        <p class="clip" :title="lineOf(mcp)"><code>{{ lineOf(mcp) }}</code></p>
        <p v-if="mcp.problem" class="path">{{ fromEngine(mcp.problem) }}</p>
        <p class="muted caption">{{ isMine(mcp) ? t('person') : t('plugin', { name: mcp.from }) }}</p>
        <template #controls>
          <!-- It shows what the engine says, so a cancelled or refused start does not leave a tick. -->
          <Check :model-value="mcp.on" @click.prevent="turn(mcp, !mcp.on)">{{ t('on') }}</Check>
          <Button @click="trying = mcp.server.name">{{ t('try') }}</Button>
          <Menu :label="t('more', { name: mcp.server.name })" :icon="Ellipsis" :items="menuOf(mcp)" />
        </template>
      </Item>
    </ul>
    <ServerForm v-if="form" v-bind="form" :names="all.filter(isMine).map((mcp) => mcp.server.name)" @close="form = null" @saved="saved" />
    <TryServer
      v-if="tried"
      :key="trying"
      :mcp="tried"
      :folder="folder"
      @close="(emit('changed'), (trying = ''))"
      @changed="emit('changed')"
      @edit="edit(tried)"
      @turn-on="(emit('turn', 'mcp', trying, true), (trying = ''))"
    />
    <Dialog v-if="removing" :title="t('removeTitle', { name: removing })" @close="removing = ''">
      <p>{{ t('removeText') }}</p>
      <template #actions>
        <Button @click="removing = ''">{{ t('cancel') }}</Button>
        <Button kind="danger" @click="act('remove_mcp', removing)">{{ t('remove') }}</Button>
      </template>
    </Dialog>
    <Dialog v-if="printed" wide :title="t('outputTitle', { name: printed.server.name })" @close="printed = null">
      <pre tabindex="0">{{ printed.output }}</pre>
      <template #actions><Button @click="printed = null">{{ t('close') }}</Button></template>
    </Dialog>
  </div>
</template>

<style scoped>
.mcp {
  display: grid;
  gap: var(--space-16);
}

.intro {
  max-width: calc(var(--layout-reading) + var(--space-64) * 2);
}

.path {
  overflow-wrap: anywhere;
}

ul {
  padding: 0;
  list-style: none;
}

pre {
  max-height: 56vh;
  padding: var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
