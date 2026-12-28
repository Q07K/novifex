<script setup>
// One saved server: what it has, what the app uses of it, and what can be done with it.
import { ArrowUp, Ellipsis, LoaderCircle, OctagonX, Pencil, RotateCw, Trash2, TriangleAlert } from '../ui/icons.js'
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import { labelsOf } from '../projects/labels.js'
import { projectAt } from '../projects/projects.js'
import { attempt, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Menu from '../ui/Menu.vue'
import { language, words } from '../words.js'
import { isOutside, short } from './address.js'
import { checks, putFirst, saveServers, seen, startCheck, stopCheck, toAtOnce, trouble } from './check.js'
import CheckView from './CheckView.vue'
import Findings from './Findings.vue'
import ServerForm from './ServerForm.vue'
import { usedWindow } from './values.js'

const props = defineProps({ server: { type: Object, required: true }, first: Boolean })
const t = words({
  en: {
    no_model: 'No model chosen',
    default: 'Default',
    asking: 'Asking…',
    connected: 'Connected',
    failed: 'Failed the check',
    gone: 'Not connected',
    no_such: 'Model missing',
    outside: 'Outside your network',
    server: 'Model server',
    edit: 'Change',
    more: 'More',
    first: 'Make it the default',
    check: 'Check',
    again: 'Check again',
    stop: 'Stop',
    hide: 'Hide the result',
    remove: 'Remove',
    missing: 'The server no longer has this model. It may have been started with another one.',
    choose: 'Choose a model',
    found: 'The server has',
    used: 'Chats use',
    window: 'Context size',
    at_once: 'Requests at the same time',
    tokens: '{n} tokens',
    unknown: 'Not known',
    ask: 'A check will tell',
    by_you: 'set by you',
    remove_title: 'Remove this server?',
    remove_text: '{model} at {address}: the key and the settings that are saved here will be deleted. The server itself and your chats stay.',
    remove_also: 'This also changes:',
    remove_chat: '1 chat uses it. It needs another model before it can go on.',
    remove_chats: '{n} chats use it. They need another model before they can go on.',
    remove_roles: 'These no longer have a model of their own: {names}',
    remove_folders: 'Folders with a model of this server lose that choice: {names}',
    chat: 'new chats',
    explore: 'looking around (/explore)',
    review: 'reviewing (/review)',
    title: 'naming chats',
    cancel: 'Cancel',
  },
  ko: {
    no_model: '고른 모델 없음',
    default: '기본',
    asking: '묻는 중…',
    connected: '연결됨',
    failed: '확인에서 문제 발견',
    gone: '연결 안 됨',
    no_such: '모델 없음',
    outside: '내 네트워크 밖',
    server: '모델 서버',
    edit: '고치기',
    more: '더 보기',
    first: '기본으로 쓰기',
    check: '확인하기',
    again: '다시 확인',
    stop: '멈추기',
    hide: '결과 닫기',
    remove: '지우기',
    missing: '이제 서버에 이 모델이 없습니다. 서버를 다른 모델로 켰을 수 있습니다.',
    choose: '모델 고르기',
    found: '서버가 가진 값',
    used: '채팅이 쓰는 값',
    window: '컨텍스트 크기',
    at_once: '동시에 처리하는 요청',
    tokens: '{n}토큰',
    unknown: '알 수 없음',
    ask: '확인하면 나옴',
    by_you: '직접 정함',
    remove_title: '이 서버를 지울까요?',
    remove_text: '{address}의 {model}: 여기에 저장한 키와 설정이 지워집니다. 서버와 채팅은 그대로 남습니다.',
    remove_also: '함께 바뀌는 것:',
    remove_chat: '이 서버를 쓰는 채팅 1개는 다른 모델을 골라야 이어서 할 수 있습니다.',
    remove_chats: '이 서버를 쓰는 채팅 {n}개는 다른 모델을 골라야 이어서 할 수 있습니다.',
    remove_roles: '따로 정한 모델이 없어지는 일: {names}',
    remove_folders: '따로 정한 모델이 없어지는 폴더: {names}',
    chat: '새 채팅',
    explore: '찾아보기(/explore)',
    review: '검토(/review)',
    title: '채팅 이름 짓기',
    cancel: '취소',
  },
})
const editing = ref(false)
watch(toAtOnce, (address) => address === props.server.address && (editing.value = true), { immediate: true })
const removing = ref(false)
const editButton = useTemplateRef('editButton')
const check = computed(() => checks[props.server.address])
const now = computed(() => seen[props.server.address])
const report = computed(() => now.value?.report)
const problem = computed(() => report.value && trouble(report.value))
const missing = computed(() => report.value && !problem.value && !report.value.models.includes(props.server.model))
const number = (n) => n.toLocaleString(language.value)
const tokens = (n) => (n ? t('tokens', { n: number(n) }) : t('unknown'))
const rows = computed(() => {
  const { window, at_once } = props.server
  return [
    { name: 'window', found: tokens(report.value?.window), used: tokens(usedWindow(window, report.value?.window)), own: window },
    { name: 'at_once', found: report.value?.at_once ? number(report.value.at_once) : t('ask'), used: number(at_once ?? 1), own: at_once },
  ]
})

/** What else changes when this server is removed. */
const effects = computed(() => {
  const isThis = (address) => address?.replace(/\/+$/, '') === props.server.address.replace(/\/+$/, '')
  const chats = Object.values(state.cards).filter((card) => ['main', 'fork'].includes(card.kind) && !card.guest && isThis(card.server)).length
  const roles = Object.entries(state.settings.values.roles ?? {}).filter(([, pick]) => isThis(pick.server)).map(([role]) => t(role))
  const folders = Object.entries(state.settings.used_in ?? {}).filter(([address]) => isThis(address)).flatMap(([, paths]) => paths)
  return [
    chats && t(chats === 1 ? 'remove_chat' : 'remove_chats', { n: number(chats) }),
    roles.length && t('remove_roles', { names: roles.join(', ') }),
    folders.length && t('remove_folders', { names: Object.values(labelsOf(folders, projectAt)).join(', ') }),
  ].filter(Boolean)
})

async function closeForm() {
  editing.value = false
  await nextTick()
  editButton.value?.$el.focus()
}

const makeFirst = () => attempt(() => saveServers((values) => putFirst(values, values.servers.find(({ address }) => address === props.server.address))))

async function remove() {
  const { address } = props.server
  removing.value = false
  if (check.value?.running) stopCheck(address)
  await attempt(() =>
    saveServers((values) => {
      // The engine also forgets where its model was chosen for some kind of work.
      values.servers = values.servers.filter((server) => server.address !== address)
    }),
  )
  delete checks[address]
  delete seen[address]
}
</script>

<template>
  <li class="card">
    <div class="head">
      <div class="names">
        <h3>{{ server.model || t('no_model') }}</h3>
        <p class="muted place">{{ report && report.kind !== 'unknown' ? report.kind : t('server') }} · {{ short(server.address) }}</p>
      </div>
      <div class="tools">
        <Button v-if="check?.running" size="small" @click="stopCheck(server.address)">{{ t('stop') }}</Button>
        <Button v-else-if="server.model" size="small" :icon="RotateCw" @click="startCheck(server)">{{ t(check ? 'again' : 'check') }}</Button>
        <Button ref="editButton" size="small" kind="quiet" :icon="Pencil" :label="t('edit')" :aria-expanded="editing" @click="editing = !editing" />
        <Menu
          size="small"
          :icon="Ellipsis"
          :label="t('more')"
          :items="[
            { label: t('first'), icon: ArrowUp, disabled: first, run: makeFirst },
            { label: t('remove'), icon: Trash2, danger: true, run: () => (removing = true) },
          ]"
        />
      </div>
    </div>
    <div class="badges">
      <Badge v-if="first">{{ t('default') }}</Badge>
      <Badge v-if="!report && now?.looking" :icon="LoaderCircle">{{ t('asking') }}</Badge>
      <Badge v-else-if="problem || missing" tone="danger" :icon="OctagonX">{{ t(problem ? 'gone' : 'no_such') }}</Badge>
      <Badge v-else-if="report && server.model && server.failed === server.model" tone="warning" :icon="TriangleAlert">{{ t('failed') }}</Badge>
      <Badge v-else-if="report">{{ t('connected') }}</Badge>
      <Badge v-if="isOutside(server.address)" tone="warning">{{ t('outside') }}</Badge>
    </div>

    <ServerForm v-if="editing" :server="server" @close="closeForm" />
    <template v-else>
      <Findings v-if="problem && !check" :findings="[problem]" />
      <Banner v-else-if="missing" tone="warning" :text="t('missing')"><Button size="small" @click="editing = true">{{ t('choose') }}</Button></Banner>
      <table>
        <thead>
          <tr>
            <td />
            <th scope="col">{{ t('found') }}</th>
            <th scope="col">{{ t('used') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in rows" :key="row.name">
            <th scope="row">{{ t(row.name) }}</th>
            <td class="numbers">{{ row.found }}</td>
            <td class="numbers">{{ row.used }}<span v-if="row.own" class="muted"> ({{ t('by_you') }})</span></td>
          </tr>
        </tbody>
      </table>
    </template>

    <template v-if="check">
      <CheckView :check="check" />
      <div v-if="!check.running"><Button size="small" @click="delete checks[server.address]">{{ t('hide') }}</Button></div>
    </template>

    <Dialog v-if="removing" :title="t('remove_title')" @close="removing = false">
      <p class="long">{{ t('remove_text', { model: server.model || t('no_model'), address: short(server.address) }) }}</p>
      <template v-if="effects.length">
        <p>{{ t('remove_also') }}</p>
        <ul class="long"><li v-for="effect in effects" :key="effect">{{ effect }}</li></ul>
      </template>
      <template #actions>
        <Button @click="removing = false">{{ t('cancel') }}</Button>
        <Button kind="danger" @click="remove">{{ t('remove') }}</Button>
      </template>
    </Dialog>
  </li>
</template>

<style scoped>
.card {
  display: grid;
  gap: var(--space-12);
  min-width: 0;
  padding-block: var(--space-16);
  border-top: var(--border-thin) solid var(--color-border);
}

.head {
  display: flex;
  align-items: start;
  gap: var(--space-12);
}

.names {
  flex: 1;
  min-width: 0;
}

h3,
.place,
.long {
  overflow-wrap: anywhere;
}

.tools,
.badges {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-16);
}

table {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

th,
td {
  padding: var(--space-4) var(--space-12) var(--space-4) 0;
  text-align: start;
  vertical-align: top;
}

thead th {
  color: var(--color-text-muted);
  font: var(--text-caption);
}

tbody th {
  font-weight: var(--weight-regular);
}

th:first-child,
td:first-child {
  width: 40%;
}
</style>
