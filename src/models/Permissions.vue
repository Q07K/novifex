<script setup>
import { computed, ref, watch } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Check from '../ui/Check.vue'
import { words } from '../words.js'
import Choice from './Choice.vue'
import FolderChoice from './FolderChoice.vue'
import From from './From.vue'
import Group from './Group.vue'
import { save } from './save.js'

const t = words({
  en: {
    mode: 'How new chats start',
    mode_text: 'You can change it in each chat at any time.',
    look: 'Look only',
    look_text: 'Reads files, but changes nothing and runs nothing.',
    ask: 'Ask first',
    ask_text: 'Changes files in the open folder by itself. Asks before commands, files elsewhere, web pages and MCP servers.',
    all: 'Allow all',
    all_text: 'Does everything without asking. Only for folders you could throw away.',
    all_warning: 'Nothing is asked, not even before password files are read or commands are run. Commands are not isolated: they can delete files anywhere on this computer and send data out.',
    trust: 'What may run without asking',
    trust_text: 'For chats that ask, from their next message on. A chat that may only look still changes nothing and runs nothing.',
    trust_unused: 'New chats start with "Allow all", so these make no difference there.',
    run: 'Commands',
    run_text: 'Tests, builds, installations and everything else that is typed into a terminal. Commands are not isolated: each one can do whatever you can do on this computer.',
    outside: 'Files outside the folder',
    outside_text: 'Reads and changes files anywhere on this computer, not only in the open folder.',
    reach: 'Web pages and MCP servers',
    reach_text: 'What the model sends there leaves this computer, and pages can contain traps for the model.',
    always: 'What always asks',
    always_text: 'These switches do not change that. Only "Allow all" does.',
    secrets: 'Files that may hold passwords or keys, such as .env, .npmrc or id_rsa',
    later: 'Changes to files that decide what runs later: everything in .git and .novifex',
    notes: 'Notes for later chats',
    terminals: 'Reading a terminal that you use yourself',
    others: 'Chats with Codex or Claude Code',
    others_text: 'Only the mode at the top applies there, not the switches and the list above. Each program decides itself what it asks about, so it may read files with passwords without asking. With "Allow all", hooks and servers that a folder brings for Claude Code start without asking too.',
    folder: 'What applies in a project',
    folder_text: 'A project can make these settings stricter with the file .novifex/settings.json, never looser.',
    now_mode: 'New chats',
    now_trust: 'Without asking',
    now_memory: 'Notes',
    now_check: 'Test command',
    nothing: 'nothing',
    on: 'on',
    off: 'off',
    none: 'none',
  },
  ko: {
    mode: '새 채팅을 시작하는 방식',
    mode_text: '채팅마다 언제든 바꿀 수 있습니다.',
    look: '보기만',
    look_text: '파일을 읽기만 합니다. 아무것도 고치지 않고 명령도 실행하지 않습니다.',
    ask: '물어보기',
    ask_text: '열린 폴더의 파일은 알아서 고칩니다. 명령, 폴더 밖의 파일, 웹 페이지, MCP 서버는 먼저 묻습니다.',
    all: '모두 허용',
    all_text: '무엇이든 묻지 않고 합니다. 없어져도 괜찮은 폴더에서만 쓰세요.',
    all_warning: '비밀번호가 든 파일을 읽거나 명령을 실행하기 전에도 묻지 않습니다. 명령은 컴퓨터와 분리되어 있지 않습니다. 컴퓨터 어디에 있는 파일이든 지울 수 있고, 데이터를 밖으로 보낼 수 있습니다.',
    trust: '묻지 않고 해도 되는 일',
    trust_text: '묻는 채팅에 다음 메시지부터 적용됩니다. 보기만 하는 채팅은 켜도 고치거나 실행하지 않습니다.',
    trust_unused: '새 채팅이 "모두 허용"으로 시작하므로 그 채팅에서는 아래 설정이 소용없습니다.',
    run: '명령 실행',
    run_text: '테스트, 빌드, 설치처럼 터미널에 입력하는 모든 것입니다. 명령은 컴퓨터와 분리되어 있지 않습니다. 내가 이 컴퓨터에서 할 수 있는 일은 명령도 모두 할 수 있습니다.',
    outside: '폴더 밖의 파일',
    outside_text: '열린 폴더뿐 아니라 컴퓨터 어디에 있는 파일이든 읽고 고칩니다.',
    reach: '웹 페이지와 MCP 서버',
    reach_text: '모델이 보내는 내용이 이 컴퓨터를 떠납니다. 웹 페이지에는 모델을 속이는 글이 숨어 있을 수 있습니다.',
    always: '언제나 묻는 일',
    always_text: '위의 설정을 켜도 묻습니다. "모두 허용"에서만 묻지 않습니다.',
    secrets: '.env, .npmrc, id_rsa처럼 비밀번호나 키가 들어 있을 수 있는 파일',
    later: '나중에 무엇이 실행될지 정하는 파일을 고치는 일: .git과 .novifex 안의 모든 파일',
    notes: '다음 채팅을 위한 메모를 남기거나 고치는 일',
    terminals: '내가 쓰는 터미널의 내용을 읽는 일',
    others: 'Codex나 Claude Code와 하는 채팅',
    others_text: '맨 위의 방식만 적용되고, 위의 스위치와 목록은 적용되지 않습니다. 무엇을 물을지는 그 프로그램이 정하므로, 비밀번호가 든 파일도 묻지 않고 읽을 수 있습니다. "모두 허용"에서는 폴더에 들어 있는 Claude Code용 훅과 서버도 묻지 않고 시작됩니다.',
    folder: '프로젝트에서 실제로 적용되는 값',
    folder_text: '프로젝트는 .novifex/settings.json 파일로 이 설정을 더 엄하게만 할 수 있습니다. 느슨하게는 못 합니다.',
    now_mode: '새 채팅',
    now_trust: '묻지 않는 일',
    now_memory: '메모',
    now_check: '테스트 명령',
    nothing: '없음',
    on: '켬',
    off: '끔',
    none: '없음',
  },
})

const values = computed(() => state.settings.values)
const from = computed(() => state.settings.from)
const mode = computed({ get: () => values.value.mode, set: (mode) => save({ mode }) })
const rights = ['run', 'outside', 'reach']
const setRight = (right, on) => save({ trust: { ...values.value.trust, [right]: on } })
const allowed = (trust) => rights.filter((right) => trust[right]).map((right) => t(right)).join(', ') || t('nothing')

const folder = ref('')
const there = ref(null)
const problem = ref('')
// The person's own settings are below those of the project, so a change of them can show here too.
watch([folder, () => state.settings], async () => {
  if (!folder.value) return
  const wanted = folder.value
  try {
    const read = await ask('settings', 'read', { folder: wanted })
    if (wanted !== folder.value) return
    there.value = read
    problem.value = ''
  } catch (error) {
    problem.value = error.message
  }
})
const rows = computed(() => {
  if (!there.value) return []
  const now = there.value.values
  return [
    ['mode', t(now.mode)],
    ['trust', now.mode === 'all' ? t('all') : allowed(now.trust)],
    ['memory', t(now.memory ? 'on' : 'off')],
    ['check', now.check || t('none')],
  ]
})
/** Problems of the project only. Those of the person are shown above every page. */
const problems = computed(() => there.value?.problems.filter((text) => !state.settings.problems.includes(text)) ?? [])
</script>

<template>
  <Group :title="t('mode')" :text="t('mode_text')" :from="from.mode">
    <Choice v-model="mode" :label="t('mode')" :options="['look', 'ask', 'all'].map((value) => ({ value, label: t(value), text: t(`${value}_text`) }))" />
    <Banner v-if="mode === 'all'" tone="warning" :text="t('all_warning')" />
  </Group>

  <Group :title="t('trust')" :text="t(mode === 'all' ? 'trust_unused' : 'trust_text')" :from="from.trust">
    <Check v-for="right in rights" :key="right" class="right" :model-value="values.trust[right]" @update:model-value="setRight(right, $event)">
      {{ t(right) }}<span class="muted text">{{ t(`${right}_text`) }}</span>
    </Check>
  </Group>

  <Group :title="t('always')" :text="t('always_text')">
    <ul>
      <li>{{ t('secrets') }}</li>
      <li>{{ t('later') }}</li>
      <li>{{ t('notes') }}</li>
      <li>{{ t('terminals') }}</li>
    </ul>
  </Group>

  <Group :title="t('others')" :text="t('others_text')" />

  <Group :title="t('folder')" :text="t('folder_text')">
    <FolderChoice v-model="folder" />
    <Banner v-if="problem" tone="danger" :text="problem" />
    <template v-else-if="there">
      <Banner v-for="text in problems" :key="text" tone="warning" :text="fromEngine(text)" />
      <table>
        <tbody>
          <tr v-for="[key, value] in rows" :key="key">
            <th scope="row">{{ t(`now_${key}`) }}</th>
            <td>{{ value }}</td>
            <td><From :from="there.from[key]" /></td>
          </tr>
        </tbody>
      </table>
    </template>
  </Group>
</template>

<style scoped>
.right {
  align-items: start;
  padding: var(--space-4) 0;
}

.right :deep(input) {
  margin-top: var(--space-2);
}

.text {
  display: block;
}

ul {
  display: grid;
  gap: var(--space-4);
  padding-inline-start: var(--space-20);
}

table {
  border-collapse: collapse;
}

th,
td {
  padding: var(--space-8) var(--space-8) var(--space-8) 0;
  border-bottom: var(--border-thin) solid var(--color-border);
  text-align: start;
  overflow-wrap: anywhere;
}

th {
  width: 120px;
  font-weight: var(--weight-medium);
}

td:last-child {
  width: 0;
  padding-inline-end: 0;
}
</style>
