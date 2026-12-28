<script>
import { reactive } from 'vue'

const EMPTY = { found: null, choice: 'other', address: '', key: '', models: [], model: '', window: '', at_once: '', silent: false, kind: '', trouble: null, wantsKey: false, looking: 0, first: true, checking: false }
// Outlives the component, so that a look at another tab does not lose what was typed.
const draft = reactive({ ...EMPTY })
let looks = 0
</script>

<script setup>
// Finds or asks for a model server, checks it and saves it. Emits `done` when that is finished.
import { ArrowLeft, KeyRound, LoaderCircle, RotateCw, Info } from '../ui/icons.js'
import { computed, nextTick, onMounted, onUnmounted, useTemplateRef, watch } from 'vue'
import { ask } from '../engine.js'
import { attempt, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import Field from '../ui/Field.vue'
import { language, words } from '../words.js'
import { place, repair, short } from './address.js'
import AtOnceField from './AtOnceField.vue'
import { checks, look, lookAt, putFirst, remember, SAVED, saveServers, savedServer, seek, sorted, startCheck, stopCheck, trouble } from './check.js'
import Select from '../ui/Select.vue'
import CheckView from './CheckView.vue'
import Findings from './Findings.vue'
import { failedOf, say, worst } from './findings.js'
import Starting from './Starting.vue'
import { atOnceFits, windowFits } from './values.js'
import WindowField from './WindowField.vue'

const emit = defineEmits(['done'])
const t = words({
  en: {
    title: 'Connect a model',
    intro: 'Novifex works with a model server that you run yourself, on this computer or on another one.',
    searching: 'Looking for model servers on this computer…',
    found: 'Found on this computer',
    none: 'No model server is running on this computer, at least not on the usual ports.',
    again: 'Look again',
    other: 'Another address',
    server: 'Model server',
    models: '{n} models',
    one: '1 model',
    locked: 'Needs a key',
    saved: 'Already connected',
    address: 'Address of the server',
    address_hint: 'As the server shows it. "/v1" at the end is added if it is missing.',
    address_bad: 'This is not an address. It looks like this: http://127.0.0.1:8000/v1',
    key: 'API key (only if the server wants one)',
    key_needed: 'API key',
    key_hint: 'Stays in the settings file on this computer. It is sent only to this server.',
    model: 'Model',
    connect: 'Connect',
    asking: 'Asking the server…',
    away: 'This server is not on your computer or your own network. Your messages and code will leave this computer and go there.',
    open: 'The connection is not encrypted, so others on the way can read them. Use https:// if the server can.',
    first: 'Use this one for new chats',
    check: 'Check and use',
    skip: 'Use without a check',
    checking: 'Checking {model}',
    check_intro: 'A few short requests, just as real work sends them. This usually takes less than a minute.',
    stop: 'Stop',
    back: 'Back',
    repeat: 'Check again',
    use: 'Use this model',
    anyway: 'Use it anyway',
  },
  ko: {
    title: '모델 연결',
    intro: '직접 켜 둔 모델 서버에 연결합니다. 이 컴퓨터에 있어도, 다른 컴퓨터에 있어도 됩니다.',
    searching: '이 컴퓨터에서 모델 서버를 찾고 있습니다…',
    found: '이 컴퓨터에서 찾은 서버',
    none: '이 컴퓨터에서 켜져 있는 모델 서버를 찾지 못했습니다. 자주 쓰는 포트만 찾아봤습니다.',
    again: '다시 찾기',
    other: '다른 주소',
    server: '모델 서버',
    models: '모델 {n}개',
    one: '모델 1개',
    locked: '키 필요',
    saved: '이미 연결됨',
    address: '서버 주소',
    address_hint: '서버 화면에 나온 주소를 넣으세요. 끝의 "/v1"은 빠져 있으면 붙여 줍니다.',
    address_bad: '주소로 읽을 수 없습니다. 이런 모양입니다: http://127.0.0.1:8000/v1',
    key: 'API 키 (서버가 달라고 할 때만)',
    key_needed: 'API 키',
    key_hint: '이 컴퓨터의 설정 파일에 저장되고, 이 서버에만 보냅니다.',
    model: '모델',
    connect: '연결',
    asking: '서버에 묻는 중…',
    away: '이 서버는 내 컴퓨터나 내 네트워크 밖에 있습니다. 대화와 코드가 이 컴퓨터를 떠나 그 서버로 갑니다.',
    open: '연결이 암호화되지 않아 중간에서 누가 볼 수도 있습니다. 서버가 https://를 지원하면 그것을 쓰세요.',
    first: '새 채팅에서 이 모델을 쓰기',
    check: '확인하고 쓰기',
    skip: '확인 없이 쓰기',
    checking: '{model} 확인',
    check_intro: '실제로 일할 때처럼 짧은 요청을 몇 개 보내 봅니다. 보통 1분이 걸리지 않습니다.',
    stop: '멈추기',
    back: '뒤로',
    repeat: '다시 확인',
    use: '이 모델 쓰기',
    anyway: '그래도 쓰기',
  },
})

const modelField = useTemplateRef('modelField')
const keyField = useTemplateRef('keyField')
const addressField = useTemplateRef('addressField')
const check = computed(() => checks[draft.address])
const others = computed(() => state.settings.values.servers?.some(({ address }) => address !== draft.address))
const KEY = ['reach.key', 'reach.badkey']
const needsKey = computed(() => KEY.includes(draft.trouble?.id))
/** The address that would be used, also while it is typed. */
const target = computed(() => (draft.choice === 'other' ? repair(draft.address)[0] : draft.address))
const away = computed(() => target.value && place(target.value) === 'away')
const addressBad = computed(() => draft.trouble?.id === 'typed')
/** The check found out that the server does not say how much the model can read at once. */
const asksWindow = computed(() => check.value?.findings.some(({ id }) => ['window.unknown', 'window.typed'].includes(id)))

async function find() {
  draft.found = null
  draft.found = (await attempt(() => ask('model', 'find'))) ?? []
  // Whatever was typed meanwhile stays.
  if (draft.found.length && !draft.address) choose(draft.found.find(({ address }) => !savedServer(address)) ?? draft.found[0])
}

function forget() {
  Object.assign(draft, { models: [], model: '', silent: false, trouble: null, looking: 0 })
}

function choose(server) {
  forget()
  draft.wantsKey = false
  if (!server) return Object.assign(draft, { choice: 'other', address: '', key: '', kind: '' })
  Object.assign(draft, { choice: server.address, address: server.address, key: '', kind: server.kind })
  if (server.models.length) offer(server.models)
  else if (savedServer(server.address)?.key) connect()
  else draft.wantsKey = true
}

function offer(models) {
  draft.models = sorted(models)
  const saved = savedServer(draft.address)
  draft.window = saved?.window ?? ''
  draft.at_once = saved?.at_once ?? ''
  draft.model = models.includes(saved?.model) ? saved.model : draft.models[0]
}

/** Known programs tell the size at the latest during the check. For any other one, the person is asked right away. */
watch([() => draft.address, () => draft.model], async ([address, model], [, before]) => {
  if (!model) return
  // The number was meant for the other model.
  if (before) draft.window = savedServer(address)?.window ?? ''
  const report = await attempt(() => look({ address, key: draft.key || null, model }))
  if (draft.address === address && draft.model === model) draft.silent = report?.kind === 'unknown' && !report.window && !trouble(report)
}, { immediate: true })

async function connect() {
  if (!repair(draft.address).length) {
    draft.trouble = { id: 'typed' }
    return addressField.value?.focus()
  }
  const mine = (draft.looking = ++looks)
  // The person stopped it or went on typing.
  const isOver = () => draft.looking !== mine
  const best = await attempt(() => seek(draft.address, draft.key || null, isOver))
  if (isOver()) return
  draft.looking = 0
  if (!best) return
  draft.address = best.address
  if (draft.choice !== 'other') draft.choice = best.address
  draft.trouble = best.problem ?? null
  if (needsKey.value) draft.wantsKey = true
  if (!best.problem) {
    draft.kind = best.report.kind
    offer(best.report.models)
  }
  await nextTick()
  if (needsKey.value) keyField.value?.focus()
  else modelField.value?.focus()
}

function stopLooking() {
  draft.looking = 0
  // The button that had the keyboard is gone.
  addressField.value?.focus()
}

const isBad = computed(() => Boolean(check.value?.error) || worst(check.value?.findings ?? []) === 'bad')

async function begin() {
  if (!windowFits(draft.window)) return
  const { address, key, model } = draft
  draft.checking = true
  // 0: whatever is saved, the person wants no number now.
  await startCheck({ address, key: key || null, model, window: draft.window || 0 })
  // Whoever still wants a model that failed for new chats has to say so.
  if (draft.address === address && isBad.value) draft.first = false
}

function submit() {
  if (draft.looking) return
  if (draft.model) begin()
  else connect()
}

async function use() {
  if (!windowFits(draft.window) || !atOnceFits(draft.at_once)) return
  const { address, model, first } = draft
  const own = check.value?.model === model && !check.value.stopped ? check.value : undefined
  const saved = await attempt(async () => {
    await saveServers((values) => {
      const place = values.servers.findIndex((server) => server.address === address)
      const failed = failedOf(check.value, model, values.servers[place]?.failed)
      const server = { ...values.servers[place], address, model, failed, ...(draft.key && { key: draft.key }), window: draft.window || undefined, at_once: draft.at_once || undefined }
      if (first || !values.servers.length) putFirst(values, server)
      else values.servers.splice(place < 0 ? values.servers.length : place, 1, server)
    })
    return true
  })
  if (!saved) return
  if (check.value?.running) stopCheck(address)
  if (own?.report) remember(address, own.report)
  else lookAt({ address, model })
  delete checks[address]
  Object.assign(draft, EMPTY)
  emit('done')
}

/** Somebody who starts a server in another window comes back to this one. */
const comeBack = () => draft.found?.length === 0 && !draft.address && find()
onMounted(() => {
  if (!draft.found) find()
  window.addEventListener('focus', comeBack)
})
onUnmounted(() => window.removeEventListener('focus', comeBack))
</script>

<template>
  <section v-if="draft.checking && check" class="connect">
    <header>
      <h1>{{ t('checking', { model: check.model }) }}</h1>
      <p class="muted">{{ t('check_intro') }}</p>
    </header>
    <CheckView :check="check" />
    <WindowField v-if="asksWindow && !check.running" v-model="draft.window" :kind="check.report?.kind" />
    <AtOnceField v-if="check.report?.at_once > 1 && !check.running" v-model="draft.at_once" :found="check.report.at_once" />
    <Check v-if="others && !check.running" v-model="draft.first">{{ t('first') }}</Check>
    <div v-if="check.running" class="actions">
      <Button @click="use">{{ t('skip') }}</Button>
      <Button @click="stopCheck(draft.address)">{{ t('stop') }}</Button>
    </div>
    <div v-else class="actions">
      <Button kind="quiet" :icon="ArrowLeft" class="back" @click="draft.checking = false">{{ t('back') }}</Button>
      <Button :icon="RotateCw" @click="begin">{{ t('repeat') }}</Button>
      <Button v-if="isBad || check.stopped" @click="use">{{ t('anyway') }}</Button>
      <Button v-else kind="primary" @click="use">{{ t('use') }}</Button>
    </div>
  </section>

  <form v-else class="connect" novalidate @submit.prevent="submit">
    <header>
      <slot />
      <h1>{{ t('title') }} <span class="muted" role="note" tabindex="0" :title="t('intro')" :aria-label="t('intro')"><Info :size="16" aria-hidden="true" /></span></h1>
    </header>

    <p v-if="!draft.found" class="searching muted" role="status"><LoaderCircle :size="16" aria-hidden="true" />{{ t('searching') }}</p>
    <fieldset v-else-if="draft.found.length">
      <legend>{{ t('found') }}</legend>
      <label v-for="server in draft.found" :key="server.address" class="server">
        <input type="radio" name="server" :checked="draft.choice === server.address" @change="choose(server)" />
        <span class="names">
          <span>{{ server.kind === 'unknown' ? t('server') : server.kind }}</span>
          <span class="muted clip">{{ short(server.address) }}</span>
        </span>
        <Badge v-if="savedServer(server.address)">{{ t('saved') }}</Badge>
        <Badge v-else-if="!server.models.length" tone="warning" :icon="KeyRound">{{ t('locked') }}</Badge>
        <Badge v-else>{{ server.models.length === 1 ? t('one') : t('models', { n: server.models.length }) }}</Badge>
      </label>
      <label class="server">
        <input type="radio" name="server" :checked="draft.choice === 'other'" @change="choose(null)" />
        <span>{{ t('other') }}</span>
      </label>
    </fieldset>
    <Banner v-else :text="t('none')"><Button size="small" :icon="RotateCw" @click="find">{{ t('again') }}</Button></Banner>

    <template v-if="draft.choice === 'other'">
      <Field v-slot="{ id, invalid, described }" :label="t('address')" :hint="t('address_hint')" :error="addressBad ? t('address_bad') : ''">
        <input :id="id" ref="addressField" v-model="draft.address" class="input" placeholder="http://127.0.0.1:8000/v1" spellcheck="false" autocapitalize="off" autocomplete="off" :aria-invalid="invalid" :aria-describedby="described" @input="forget" />
      </Field>
    </template>
    <Field v-if="draft.choice === 'other' || draft.wantsKey" v-slot="{ id, invalid, described }" :label="t(draft.wantsKey ? 'key_needed' : 'key')" :hint="t('key_hint')" :error="needsKey && draft.trouble.text ? say(draft.trouble, language).text : ''">
      <input :id="id" ref="keyField" v-model="draft.key" class="input" type="password" autocomplete="off" :placeholder="savedServer(draft.address)?.key === SAVED ? '••••••••' : ''" :aria-invalid="invalid" :aria-describedby="described" @input="forget" />
    </Field>
    <Findings v-if="draft.trouble?.text && !needsKey" role="alert" :findings="[draft.trouble]" />

    <Field v-if="draft.models.length" v-slot="{ id }" :label="t('model')">
      <Select :id="id" ref="modelField" v-model="draft.model">
        <option v-for="name in draft.models" :key="name">{{ name }}</option>
      </Select>
    </Field>
    <WindowField v-if="draft.silent" v-model="draft.window" :kind="draft.kind" />
    <Banner v-if="away" tone="warning" :text="[t('away'), target.startsWith('http:') && t('open')].filter(Boolean).join(' ')" />
    <Check v-if="draft.models.length && others" v-model="draft.first">{{ t('first') }}</Check>

    <div class="actions">
      <template v-if="draft.models.length">
        <Button @click="use">{{ t('skip') }}</Button>
        <Button kind="primary" type="submit">{{ t('check') }}</Button>
      </template>
      <Button v-if="draft.looking" @click="stopLooking">{{ t('stop') }}</Button>
      <Button v-if="draft.found && !draft.models.length" kind="primary" type="submit" :busy="draft.looking > 0">{{ t(draft.looking ? 'asking' : 'connect') }}</Button>
    </div>
    <Starting v-if="draft.found?.length === 0 && !draft.models.length" />
  </form>
</template>

<style scoped>
.connect {
  display: grid;
  gap: var(--space-20);
  width: 100%;
  max-width: calc(var(--layout-reading) + 2 * var(--space-24));
  margin: auto;
  padding: var(--space-24);
}

header {
  display: grid;
  gap: var(--space-8);
}

.searching {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-large);
}

.searching svg {
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}

fieldset {
  display: grid;
  gap: var(--space-8);
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0 0 var(--space-8);
  font-weight: var(--weight-medium);
}

.server {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  min-height: var(--control-large);
  padding: var(--space-4) var(--space-12);
  border: 0;
  outline: var(--border-thin) solid var(--color-border-control);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
}

.server:hover {
  background: var(--color-hover);
}

.server:has(:checked) {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}

.server:has(:focus-visible) {
  outline: var(--border-thick) solid var(--color-focus);
  outline-offset: 2px;
}

.server input {
  outline: none;
}

.names {
  display: flex;
  flex: 1;
  flex-wrap: wrap;
  gap: 0 var(--space-8);
  min-width: 0;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-8);
}

.back {
  margin-inline-end: auto;
}
</style>
