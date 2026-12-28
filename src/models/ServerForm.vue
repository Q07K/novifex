<script setup>
// Changes a saved server. Everything that is left empty is decided by the app or the server. Emits `close`.
import { computed, onMounted, onUnmounted, reactive, ref, useTemplateRef } from 'vue'
import { unsavedWhile } from '../layout/unsaved.js'
import { attempt, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import Field from '../ui/Field.vue'
import { language, words } from '../words.js'
import { place, repair } from './address.js'
import { lookAt, SAVED, saveServers, seek, seen, sorted, trouble } from './check.js'
import { ChevronRight } from '../ui/icons.js'
import Select from '../ui/Select.vue'
import Findings from './Findings.vue'
import { readExtra, startsAt, usedWindow, windowFits } from './values.js'
import WindowField from './WindowField.vue'

const props = defineProps({ server: { type: Object, required: true } })
const emit = defineEmits(['close'])
const t = words({
  en: {
    address: 'Address',
    address_bad: 'This is not an address. It looks like this: http://127.0.0.1:8000/v1',
    address_twice: 'This server is already in the list.',
    address_moved: 'Chats with the old address need to choose a model again before they go on.',
    away: 'This server is not on your computer or your own network. Your messages and code will leave this computer and go there.',
    key: 'API key',
    key_saved: 'A key is saved. Leave this empty to keep it.',
    key_gone: 'The saved key will be deleted.',
    key_moved: 'The saved key belongs to the old address. Enter it again if the new one needs it.',
    key_none: 'Only if the server wants one. It is kept in your settings file as it is, not encrypted.',
    key_forget: 'Delete the saved key',
    key_keep: 'Keep the saved key',
    model: 'Model',
    model_empty: 'Choose a model.',
    model_gone: 'This server does not have {model}. Choose another one.',
    at_once: 'Requests at the same time',
    at_once_hint: 'With more than 1, several chats work at the same time, but each one gets slower.',
    at_once_most: 'The server can take {found}. With more than 1, several chats work at the same time, but each one gets slower.',
    at_once_bad: 'A whole number from 1 to 64.',
    special: 'For special cases',
    compact: 'Size at which chats are shortened, in tokens',
    compact_hint: 'From about {clears} tokens on, older results are left out, and from about {sums} on, older messages are summarised. Empty: only when the context is nearly full. With a smaller number that happens more often, and each time the model has to read a part of the chat again.',
    compact_most: 'This is more than the context, so the context counts.',
    compact_empty: 'Automatic',
    compact_bad: 'A whole number from 4,096 to 10,000,000.',
    temperature: 'Temperature',
    temperature_hint: 'How freely the model picks its words: low is steady, high is varied. Leave it empty if the maker of the model names no value.',
    temperature_empty: 'The server decides',
    temperature_bad: 'A number from 0 to 2.',
    thinking: 'Send the model its earlier thoughts again',
    thinking_text: 'Only for models whose maker asks for it. It takes more of the window.',
    extra: 'Extra fields for every request, as JSON',
    extra_hint: 'For example {"chat_template_kwargs": {"enable_thinking": false}}',
    extra_json: 'This is not valid JSON. Names and texts need "double quotes".',
    extra_object: 'It has to start with { and end with }.',
    extra_own: 'The app sets "{name}" itself, so it cannot be here.',
    cancel: 'Cancel',
    save: 'Save',
    anyway: 'Save anyway',
  },
  ko: {
    address: '주소',
    address_bad: '주소로 읽을 수 없습니다. 이런 모양입니다: http://127.0.0.1:8000/v1',
    address_twice: '이미 목록에 있는 서버입니다.',
    address_moved: '앞의 주소를 쓰던 채팅은 모델을 다시 골라야 이어서 할 수 있습니다.',
    away: '이 서버는 내 컴퓨터나 내 네트워크 밖에 있습니다. 대화와 코드가 이 컴퓨터를 떠나 그 서버로 갑니다.',
    key: 'API 키',
    key_saved: '저장한 키가 있습니다. 그대로 쓰려면 비워 두세요.',
    key_gone: '저장한 키를 지웁니다.',
    key_moved: '저장한 키는 앞의 주소에서 쓰던 것입니다. 새 주소에도 필요하면 다시 넣으세요.',
    key_none: '서버가 달라고 할 때만 넣으세요. 암호화하지 않고 내 설정 파일에 저장합니다.',
    key_forget: '저장한 키 지우기',
    key_keep: '저장한 키 그대로 두기',
    model: '모델',
    model_empty: '모델을 고르세요.',
    model_gone: '이 서버에는 {model} 모델이 없습니다. 다른 모델을 고르세요.',
    at_once: '동시에 보내는 요청',
    at_once_hint: '2 이상이면 여러 채팅이 함께 일하지만 하나하나는 느려집니다.',
    at_once_most: '서버는 {found}개까지 받습니다. 2 이상이면 여러 채팅이 함께 일하지만 하나하나는 느려집니다.',
    at_once_bad: '1부터 64까지의 정수를 넣으세요.',
    special: '특별한 경우에만',
    compact: '채팅을 줄이는 기준 크기(토큰)',
    compact_hint: '약 {clears}토큰부터 오래된 결과를 덜어 내고, 약 {sums}토큰부터 앞 대화를 요약합니다. 비워 두면 컨텍스트가 거의 찼을 때만 줄입니다. 작게 하면 더 자주 줄이고, 줄일 때마다 모델이 채팅의 일부를 다시 읽습니다.',
    compact_most: '컨텍스트보다 큰 수라서 컨텍스트 크기에 맞춥니다.',
    compact_empty: '자동',
    compact_bad: '4,096부터 10,000,000까지의 정수를 넣으세요.',
    temperature: '온도',
    temperature_hint: '모델이 낱말을 얼마나 자유롭게 고르는지 정합니다. 낮으면 한결같고 높으면 다양합니다. 모델 만든 곳이 권하는 값이 없으면 비워 두세요.',
    temperature_empty: '서버가 정함',
    temperature_bad: '0부터 2까지의 수를 넣으세요.',
    thinking: '모델에게 앞서 한 생각을 다시 보내기',
    thinking_text: '모델 만든 곳이 그러라고 할 때만 켜세요. 컨텍스트를 더 씁니다.',
    extra: '요청마다 덧붙일 항목(JSON)',
    extra_hint: '예: {"chat_template_kwargs": {"enable_thinking": false}}',
    extra_json: '올바른 JSON이 아닙니다. 이름과 글자는 "큰따옴표"로 감싸야 합니다.',
    extra_object: '{로 시작해서 }로 끝나야 합니다.',
    extra_own: '"{name}"은(는) 앱이 직접 정하는 항목이라 넣을 수 없습니다.',
    cancel: '취소',
    save: '저장',
    anyway: '그래도 저장',
  },
})

const { server } = props
const draft = reactive({
  address: server.address,
  key: '',
  forget: false,
  model: server.model ?? '',
  window: server.window ?? '',
  at_once: server.at_once ?? '',
  compact: server.compact ?? '',
  temperature: server.temperature ?? '',
  send_thinking: server.send_thinking ?? false,
  extra: server.extra ? JSON.stringify(server.extra, null, 2) : '',
})
const before = JSON.stringify(draft)
unsavedWhile(() => JSON.stringify(draft) !== before)
const special = server.compact !== undefined || server.temperature !== undefined || server.send_thinking || Boolean(server.extra)
const first = useTemplateRef('first')
onMounted(() => first.value.focus())

/** What a new address answered: { address, report, problem }. */
const other = ref(null)
const busy = ref(false)
let gone = false
onUnmounted(() => (gone = true))
const tried = ref(false)
const twice = ref(false)
const addresses = computed(() => repair(draft.address))
const moved = computed(() => draft.address.trim() !== server.address && !addresses.value.includes(server.address))
const report = computed(() => (moved.value ? other.value?.report : seen[server.address]?.report))
const models = computed(() => (report.value && !trouble(report.value) ? sorted(report.value.models) : []))
const saved = computed(() => server.key && !moved.value)
const extra = computed(() => readExtra(draft.extra))

const whole = (value, least, most = Infinity) => value === '' || (Number.isInteger(value) && value >= least && value <= most)
const errors = computed(() => ({
  address: !addresses.value.length ? t('address_bad') : twice.value ? t('address_twice') : '',
  model: !draft.model.trim() ? tried.value && t('model_empty') : models.value.length && !models.value.includes(draft.model) ? t('model_gone', { model: draft.model }) : '',
  window: !windowFits(draft.window),
  compact: windowFits(draft.compact) ? '' : t('compact_bad'),
  at_once: whole(draft.at_once, 1, 64) ? '' : t('at_once_bad'),
  temperature: draft.temperature === '' || (draft.temperature >= 0 && draft.temperature <= 2) ? '' : t('temperature_bad'),
  extra: extra.value.error ? t(`extra_${extra.value.error}`, extra.value) : '',
}))
const number = (n) => n.toLocaleString(language.value)
const compactHint = computed(() => {
  const window = usedWindow(windowFits(draft.window) && draft.window, report.value?.window)
  const { clears, sums } = startsAt(window, draft.compact)
  return [t('compact_hint', { clears: number(clears), sums: number(sums) }), draft.compact > window && t('compact_most')].filter(Boolean).join(' ')
})
const keyHint = computed(() => t(draft.forget ? 'key_gone' : saved.value ? 'key_saved' : server.key ? 'key_moved' : 'key_none'))

function changePlace() {
  other.value = null
  twice.value = false
}

async function submit() {
  tried.value = true
  if (busy.value || Object.values(errors.value).some(Boolean) || !draft.model.trim()) return
  let address = server.address
  if (moved.value) {
    const again = other.value
    if (!again) {
      busy.value = true
      const { address: typed } = draft
      const found = await attempt(() => seek(typed, draft.key, () => gone || draft.address !== typed))
      busy.value = false
      if (!found) return
      other.value = found
    }
    address = other.value.address
    twice.value = state.settings.values.servers.some((s) => s.address === address)
    if (twice.value || errors.value.model) return
    // The second time, the person wants it although nobody answers.
    if (other.value.problem && !again) return
  }
  const key = draft.key || (saved.value && !draft.forget ? SAVED : null)
  const wanted = {
    address,
    key,
    model: draft.model.trim(),
    window: draft.window,
    at_once: draft.at_once,
    compact: draft.compact,
    temperature: draft.temperature,
    send_thinking: draft.send_thinking || null,
    extra: extra.value.value,
  }
  const next = Object.fromEntries(Object.entries(wanted).filter(([, value]) => value !== null && value !== ''))
  const done = await attempt(async () => {
    await saveServers((values) => {
      values.servers = values.servers.map((s) => (s.address === server.address ? next : s))
      if (address === server.address) return
      for (const pick of Object.values(values.roles)) {
        if (pick.server !== server.address) continue
        // The new address has the model that was chosen here, but maybe not the old one.
        Object.assign(pick, { server: address, ...(pick.model === server.model && { model: next.model }) })
      }
    })
    return true
  })
  if (!done) return
  lookAt(next)
  emit('close')
}
</script>

<template>
  <form novalidate @submit.prevent="submit" @keydown.esc="emit('close')">
    <Field v-slot="{ id, invalid, described }" :label="t('model')" :error="errors.model || ''">
      <Select v-if="models.length" :id="id" ref="first" v-model="draft.model" :aria-invalid="invalid" :aria-describedby="described">
        <option v-if="!models.includes(draft.model)" disabled>{{ draft.model }}</option>
        <option v-for="name in models" :key="name">{{ name }}</option>
      </Select>
      <input v-else :id="id" ref="first" v-model="draft.model" class="input" spellcheck="false" autocomplete="off" :aria-invalid="invalid" :aria-describedby="described" />
    </Field>
    <div class="pair">
      <WindowField v-model="draft.window" :found="report?.window" :kind="report?.kind" />
      <Field v-slot="{ id, invalid, described }" :label="t('at_once')" :hint="t(report?.at_once ? 'at_once_most' : 'at_once_hint', { found: report?.at_once })" :error="errors.at_once">
        <input :id="id" v-model.number="draft.at_once" class="input numbers" type="number" min="1" max="64" placeholder="1" :aria-invalid="invalid" :aria-describedby="described" />
      </Field>
    </div>
    <Field v-slot="{ id, invalid, described }" :label="t('address')" :hint="moved ? t('address_moved') : ''" :error="errors.address">
      <input :id="id" v-model="draft.address" class="input" spellcheck="false" autocapitalize="off" autocomplete="off" :aria-invalid="invalid" :aria-describedby="described" @input="changePlace" />
    </Field>
    <Banner v-if="addresses.length && place(addresses[0]) === 'away'" tone="warning" :text="t('away')" />
    <Findings v-if="other?.problem" role="alert" :findings="[other.problem]" />
    <div class="key">
      <Field v-slot="{ id, described }" :label="t('key')" :hint="keyHint">
        <input :id="id" v-model="draft.key" class="input" type="password" autocomplete="off" :placeholder="saved && !draft.forget ? '••••••••' : ''" :aria-describedby="described" @input="changePlace" />
      </Field>
      <Button v-if="saved && !draft.key" @click="draft.forget = !draft.forget">{{ t(draft.forget ? 'key_keep' : 'key_forget') }}</Button>
    </div>
    <details :open="special">
      <summary><ChevronRight :size="16" aria-hidden="true" />{{ t('special') }}</summary>
      <div class="special">
        <Field v-slot="{ id, invalid, described }" :label="t('compact')" :hint="compactHint" :error="errors.compact">
          <input :id="id" v-model.number="draft.compact" class="input numbers short" type="number" min="4096" step="1024" :placeholder="t('compact_empty')" :aria-invalid="invalid" :aria-describedby="described" />
        </Field>
        <Field v-slot="{ id, invalid, described }" :label="t('temperature')" :hint="t('temperature_hint')" :error="errors.temperature">
          <input :id="id" v-model.number="draft.temperature" class="input numbers short" type="number" min="0" max="2" step="0.1" :placeholder="t('temperature_empty')" :aria-invalid="invalid" :aria-describedby="described" />
        </Field>
        <Check v-model="draft.send_thinking" class="thinking">{{ t('thinking') }}<span class="muted caption text">{{ t('thinking_text') }}</span></Check>
        <Field v-slot="{ id, invalid, described }" :label="t('extra')" :hint="t('extra_hint')" :error="errors.extra">
          <textarea :id="id" v-model="draft.extra" class="input code" rows="4" spellcheck="false" :aria-invalid="invalid" :aria-describedby="described" />
        </Field>
      </div>
    </details>
    <div class="actions">
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="primary" type="submit" :busy="busy">{{ t(other?.problem ? 'anyway' : 'save') }}</Button>
    </div>
  </form>
</template>

<style scoped>
form,
.special {
  display: grid;
  gap: var(--space-16);
}

.pair {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  align-items: start;
  gap: var(--space-16);
}

.key {
  display: flex;
  gap: var(--space-8);
}

.key .field {
  flex: 1;
  min-width: 0;
}

/* Next to the field, not to its label or hint. */
.key .button {
  margin-top: 24px;
}

summary {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: var(--control-small);
  font-weight: var(--weight-medium);
}

.special {
  padding-top: var(--space-12);
}

.short {
  max-width: 200px;
}

.code {
  font: var(--text-code);
}

.thinking {
  align-items: start;
}

.thinking :deep(input) {
  margin-top: var(--space-2);
}

.text {
  display: block;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-8);
}
</style>
