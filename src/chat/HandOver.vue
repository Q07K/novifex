<script setup>
// Hands a piece of work to a helper. The person chooses by what the helper knows at the start, not by technical names.
import { computed, ref, watch } from 'vue'
import { ask } from '../engine.js'
import { unsavedWhile } from '../layout/unsaved.js'
import { isOutside } from '../models/address.js'
import ModelSelect from '../models/ModelSelect.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { taskFor, t as common } from './helpers.js'
import { namesOf } from './pictures.js'
import Select from '../ui/Select.vue'
import Pieces from './Pieces.vue'

const props = defineProps({
  chat: { type: String, required: true },
  text: { type: String, default: '' },
  /** What the person brought into the message, see pieces.js. */
  pieces: { type: Array, default: () => [] },
  role: { type: String, default: 'explore' },
})
const emit = defineEmits(['close', 'started'])
const t = words({
  en: {
    title: 'Hand over work',
    task: 'What should be done?',
    knows: 'What the helper knows at the start',
    fresh: 'Starts afresh',
    freshHint: 'Knows what you write here, your first message and the rules of the project. Good for looking around.',
    carry: 'Takes over the chat',
    carryHint: 'Knows the whole chat, so less space is left for the work. Good when the story so far matters.',
    how: 'Kind of work',
    explore: 'Look around and report',
    review: 'Review critically',
    model: 'Model',
    settings: 'As set for this kind of work',
    same: 'The model of the chat, because it reuses what the server has read',
    outside: 'This server is outside your network. The code goes there.',
    gets: 'Whoever reviews also gets the changes of this chat.',
    note: 'A helper only looks and changes nothing. Its report comes back, not its whole conversation.',
    cancel: 'Cancel',
    start: 'Hand over',
  },
  ko: {
    title: '일 맡기기',
    task: '무엇을 할까요?',
    knows: '도우미가 알고 시작하는 것',
    fresh: '새로 시작',
    freshHint: '여기 적은 내용, 채팅의 첫 지시, 프로젝트 규칙만 압니다. 찾아보는 일에 맞습니다.',
    carry: '대화를 이어받기',
    carryHint: '지금까지의 대화를 모두 압니다. 그만큼 일할 자리가 줄어듭니다. 앞 이야기가 중요한 일에 맞습니다.',
    how: '일의 종류',
    explore: '찾아보고 보고하기',
    review: '비판적으로 검토하기',
    model: '모델',
    settings: '설정에서 정한 대로',
    same: '채팅의 모델을 그대로 씁니다. 서버가 이미 읽은 내용을 다시 쓰기 때문입니다.',
    outside: '내 네트워크 밖의 서버입니다. 코드가 그곳으로 나갑니다.',
    gets: '검토할 때는 이 채팅이 바꾼 내용도 함께 받습니다.',
    note: '도우미는 보기만 하고 아무것도 고치지 않습니다. 대화 전체가 아니라 마지막 보고만 돌아옵니다.',
    cancel: '취소',
    start: '맡기기',
  },
})
const text = ref(props.text)
unsavedWhile(() => text.value.trim() && text.value !== props.text)
const role = ref(props.role)
const carry = ref(false)
const pick = ref({ server: '', model: '' })
const busy = ref(false)
const error = ref('')
const ready = computed(() => text.value.trim() || props.pieces.length || role.value === 'review')
watch([text, role, carry, pick], () => (error.value = ''))

async function start() {
  if (!ready.value || busy.value) return
  busy.value = true
  error.value = ''
  const own = !carry.value && pick.value.model ? pick.value : {}
  const task = taskFor(role.value, { text: text.value, pieces: props.pieces })
  try {
    const { chat } = await ask('chat', 'help', { chat: props.chat, role: role.value, text: task, pictures: namesOf(props.pieces), carry: carry.value, ...own })
    emit('started', chat)
  } catch (failed) {
    error.value = failed.message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Dialog :title="t('title')" @close="emit('close')">
    <Field v-slot="{ id }" :label="t('task')">
      <textarea :id="id" v-model="text" class="input" rows="3" autofocus :placeholder="role === 'review' && !pieces.length ? common('reviewAll') : ''" />
    </Field>
    <Pieces v-if="pieces.length" :pieces="pieces" />
    <fieldset>
      <legend>{{ t('knows') }}</legend>
      <label v-for="way in ['fresh', 'carry']" :key="way" class="way">
        <input v-model="carry" type="radio" name="way" :value="way === 'carry'" />
        <span><b>{{ t(way) }}</b><span class="muted caption">{{ t(`${way}Hint`) }}</span></span>
      </label>
    </fieldset>
    <Field v-if="!carry" v-slot="{ id }" :label="t('how')">
      <Select :id="id" v-model="role">
        <option v-for="name in ['explore', 'review']" :key="name" :value="name">{{ t(name) }}</option>
      </Select>
    </Field>
    <Field v-if="!carry" v-slot="{ id }" :label="t('model')">
      <ModelSelect :id="id" v-model="pick" :same="t('settings')" />
    </Field>
    <p v-else class="muted caption">{{ t('same') }}</p>
    <Banner v-if="!carry && isOutside(pick.server)" tone="warning" :text="t('outside')" />
    <p class="muted caption">{{ [role === 'review' && t('gets'), t('note')].filter(Boolean).join(' ') }}</p>
    <Banner v-if="error" tone="danger" :text="error" />
    <template #actions>
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="primary" :disabled="!ready" :busy="busy" @click="start">{{ t('start') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
fieldset {
  display: grid;
  gap: var(--space-8);
  min-width: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  margin-block-end: var(--space-4);
  padding: 0;
  font-weight: var(--weight-medium);
}

.way {
  display: flex;
  align-items: baseline;
  gap: var(--space-8);
}

.way > span {
  display: grid;
}

b {
  font-weight: var(--weight-medium);
}
</style>
