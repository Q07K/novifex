<script setup>
// Adds or changes an MCP server, by hand or from the JSON that its README shows.
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { unsavedWhile } from '../layout/unsaved.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { joinLine, joinPairs, readServers, splitLine, splitPairs, tidyName } from './mcp-text.js'

const props = defineProps({
  /** What the form starts with. */
  server: { type: Object, default: () => ({ name: '' }) },
  /** This server exists and keeps its name. */
  change: Boolean,
  /** Names that are taken. */
  names: { type: Array, required: true },
})
const emit = defineEmits(['close', 'saved'])
const t = words({
  en: {
    add: 'Add an MCP server',
    edit: 'Change {name}',
    way: 'How to add it',
    paste: 'Paste JSON',
    form: 'Fill in a form',
    json: 'JSON from the README of the server',
    jsonHint: 'Usually it starts with "mcpServers". You can paste several servers at once.',
    json_json: 'This cannot be read as JSON.',
    json_none: 'There is no server in this. It needs a "command" or a "url".',
    skipped: '{names} speaks an old form of MCP (SSE) that Novifex does not support.',
    found: 'Found',
    taken: 'There is already a server with this name. It will be replaced.',
    name: 'Name',
    nameHint: 'Letters, digits, dashes and underscores.',
    nameMissing: 'Give it a name.',
    nameTaken: 'There is already a server with this name.',
    kind: 'What it is',
    program: 'A program on this computer',
    address: 'An address',
    command: 'Command',
    commandHint: 'As you would type it in a terminal. Put parts with spaces in quotes.',
    commandMissing: 'Write the command that starts it.',
    env: 'Variables (optional)',
    envHint: 'One per line, NAME=value. Your commands and other servers do not see them. They are kept in your settings file as they are, not encrypted.',
    url: 'Address',
    urlWrong: 'The address starts with https:// or http://.',
    headers: 'Headers (optional)',
    headersHint: 'One per line, such as "Authorization: Bearer" and your key. They are kept in your settings file as they are, not encrypted.',
    line: 'This line has no name: {line}',
    saved: 'Values you saved before read "(saved)". Leave that to keep them.',
    cancel: 'Cancel',
    save: 'Save',
    next: 'Add',
    several: 'Add {n} servers',
  },
  ko: {
    add: 'MCP 서버 추가',
    edit: '{name} 고치기',
    way: '추가하는 방법',
    paste: 'JSON 붙여넣기',
    form: '직접 채우기',
    json: '서버의 README에 있는 JSON',
    jsonHint: '보통 "mcpServers"로 시작합니다. 여러 서버를 한꺼번에 붙여넣어도 됩니다.',
    json_json: 'JSON으로 읽을 수 없습니다.',
    json_none: '서버가 들어 있지 않습니다. "command"나 "url"이 있어야 합니다.',
    skipped: '{names}: Novifex가 지원하지 않는 옛 방식(SSE)입니다.',
    found: '찾은 서버',
    taken: '같은 이름의 서버가 이미 있어 새 것으로 바뀝니다.',
    name: '이름',
    nameHint: '글자, 숫자, -, _를 쓸 수 있습니다.',
    nameMissing: '이름을 적어 주세요.',
    nameTaken: '같은 이름의 서버가 이미 있습니다.',
    kind: '종류',
    program: '이 컴퓨터의 프로그램',
    address: '주소',
    command: '명령',
    commandHint: '터미널에 치는 그대로 적습니다. 띄어쓰기가 있는 부분은 따옴표로 묶어 주세요.',
    commandMissing: '서버를 시작하는 명령을 적어 주세요.',
    env: '환경 변수 (선택)',
    envHint: '한 줄에 하나씩 이름=값으로 적습니다. 내 명령이나 다른 서버에는 보이지 않습니다. 암호화하지 않고 내 설정 파일에 그대로 저장합니다.',
    url: '주소',
    urlWrong: '주소는 https://나 http://로 시작합니다.',
    headers: '헤더 (선택)',
    headersHint: '한 줄에 하나씩, 예를 들어 "Authorization: Bearer"와 키를 적습니다. 암호화하지 않고 내 설정 파일에 그대로 저장합니다.',
    line: '이름이 없는 줄입니다: {line}',
    saved: '전에 저장한 값은 "(saved)"로 보입니다. 그대로 두면 바뀌지 않습니다.',
    cancel: '취소',
    save: '저장',
    next: '추가',
    several: '서버 {n}개 추가',
  },
})

const way = ref(props.server.name ? 'form' : 'paste')
const pasted = ref('')
const name = ref(props.server.name)
const kind = ref(props.server.url ? 'address' : 'program')
const command = ref(props.server.command ? joinLine([props.server.command, ...(props.server.args ?? [])]) : '')
const env = ref(joinPairs(props.server.env))
const url = ref(props.server.url ?? '')
const headers = ref(joinPairs(props.server.headers, ':'))
const written = () => JSON.stringify([pasted, name, command, env, url, headers].map((field) => field.value))
const before = written()
unsavedWhile(() => written() !== before)
/** Mistakes show after the first try, not while typing. */
const pressed = ref(false)
const refused = ref('')
const busy = ref(false)
const hasSaved = Object.values({ ...props.server.env, ...props.server.headers }).includes('(saved)')

const read = computed(() => {
  if (!pasted.value.trim()) return { servers: [], skipped: [], wrong: '' }
  try {
    return { ...readServers(pasted.value), wrong: '' }
  } catch (error) {
    return { servers: [], skipped: [], wrong: t(`json_${error.message}`) }
  }
})
const pairs = (text, sign) => {
  try {
    return { value: splitPairs(text, sign), wrong: '' }
  } catch (error) {
    return { value: {}, wrong: t('line', { line: error.message }) }
  }
}
const typed = computed(() => {
  const own = tidyName(name.value)
  const words = splitLine(command.value)
  const variables = pairs(env.value)
  const head = pairs(headers.value, ':')
  const isProgram = kind.value === 'program'
  return {
    server: isProgram ? { name: own, command: words[0], args: words.slice(1), env: variables.value } : { name: own, url: url.value.trim(), headers: head.value },
    wrong: {
      name: !own ? t('nameMissing') : !props.change && props.names.includes(own) ? t('nameTaken') : '',
      command: isProgram && !words.length ? t('commandMissing') : '',
      env: isProgram ? variables.wrong : '',
      url: !isProgram && !/^https?:\/\/[^\s/]+/.test(url.value.trim()) ? t('urlWrong') : '',
      headers: isProgram ? '' : head.wrong,
    },
  }
})
const wrong = (field) => (pressed.value ? typed.value.wrong[field] : '')

async function save() {
  pressed.value = true
  const servers = way.value === 'paste' ? read.value.servers : [typed.value.server]
  if (!servers.length || (way.value === 'form' && Object.values(typed.value.wrong).some(Boolean))) return
  busy.value = true
  refused.value = ''
  try {
    for (const server of servers) await ask('extend', 'save_mcp', server)
    emit('saved', servers.map((server) => server.name))
  } catch (error) {
    refused.value = error.message
  }
  busy.value = false
}
</script>

<template>
  <Dialog wide :title="change ? t('edit', server) : t('add')" @close="emit('close')">
    <form class="form" @submit.prevent="save">
      <fieldset v-if="!server.name">
        <legend class="unseen">{{ t('way') }}</legend>
        <label v-for="one in ['paste', 'form']" :key="one"><input v-model="way" type="radio" name="way" :value="one" />{{ t(one) }}</label>
      </fieldset>
      <template v-if="way === 'paste'">
        <Field v-slot="{ id, invalid, described }" :label="t('json')" :hint="t('jsonHint')" :error="read.wrong">
          <textarea :id="id" v-model="pasted" class="input code" rows="9" spellcheck="false" autofocus :aria-invalid="invalid" :aria-describedby="described" placeholder='{ "mcpServers": { "name": { "command": "npx", "args": ["-y", "package"] } } }' />
        </Field>
        <div v-if="read.servers.length" role="status">
          <h3>{{ t('found') }}</h3>
          <ul>
            <li v-for="one in read.servers" :key="one.name">
              <b>{{ one.name }}</b> <code>{{ one.url ?? joinLine([one.command, ...one.args]) }}</code>
              <p v-if="names.includes(one.name)" class="muted">{{ t('taken') }}</p>
            </li>
          </ul>
        </div>
        <Banner v-if="read.skipped.length" tone="warning" :text="t('skipped', { names: read.skipped.join(', ') })" />
      </template>
      <template v-else>
        <Field v-slot="{ id, invalid, described }" :label="t('name')" :hint="t('nameHint')" :error="wrong('name')">
          <input :id="id" v-model="name" class="input" :disabled="change" :aria-invalid="invalid" :aria-describedby="described" @change="name = tidyName(name)" />
        </Field>
        <fieldset>
          <legend>{{ t('kind') }}</legend>
          <label v-for="one in ['program', 'address']" :key="one"><input v-model="kind" type="radio" name="kind" :value="one" />{{ t(one) }}</label>
        </fieldset>
        <template v-if="kind === 'program'">
          <Field v-slot="{ id, invalid, described }" :label="t('command')" :hint="t('commandHint')" :error="wrong('command')">
            <input :id="id" v-model="command" class="input code" spellcheck="false" placeholder="npx -y package" :aria-invalid="invalid" :aria-describedby="described" />
          </Field>
          <Field v-slot="{ id, invalid, described }" :label="t('env')" :hint="t('envHint')" :error="wrong('env')">
            <textarea :id="id" v-model="env" class="input code" rows="3" spellcheck="false" :aria-invalid="invalid" :aria-describedby="described" />
          </Field>
        </template>
        <template v-else>
          <Field v-slot="{ id, invalid, described }" :label="t('url')" :error="wrong('url')">
            <input :id="id" v-model="url" class="input code" spellcheck="false" placeholder="https://example.com/mcp" :aria-invalid="invalid" :aria-describedby="described" />
          </Field>
          <Field v-slot="{ id, invalid, described }" :label="t('headers')" :hint="t('headersHint')" :error="wrong('headers')">
            <textarea :id="id" v-model="headers" class="input code" rows="3" spellcheck="false" :aria-invalid="invalid" :aria-describedby="described" />
          </Field>
        </template>
        <p v-if="hasSaved" class="muted">{{ t('saved') }}</p>
      </template>
      <Banner v-if="refused" tone="danger" :text="refused" />
      <button type="submit" hidden />
    </form>
    <template #actions>
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="primary" :busy="busy" :disabled="way === 'paste' && !read.servers.length" @click="save">
        {{ change ? t('save') : way === 'paste' && read.servers.length > 1 ? t('several', { n: read.servers.length }) : t('next') }}
      </Button>
    </template>
  </Dialog>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-16);
  min-width: 0;
}

fieldset {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4) var(--space-20);
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0;
  margin-bottom: var(--space-4);
  font-weight: var(--weight-medium);
}

fieldset label {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-small);
}

.code {
  font: var(--text-code);
}

ul {
  display: grid;
  gap: var(--space-4);
  padding: 0;
  margin-top: var(--space-4);
  list-style: none;
}

li {
  overflow-wrap: anywhere;
}
</style>
