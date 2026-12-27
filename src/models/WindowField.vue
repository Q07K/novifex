<script setup>
// How many tokens the model can read at once. Few people know the number, so this says where to find it.
import { computed } from 'vue'
import Field from '../ui/Field.vue'
import { language, words } from '../words.js'
import { usedWindow, windowFits } from './values.js'

/** `found` is what the server says, `kind` is the program. */
const props = defineProps({ found: { type: Number, default: null }, kind: { type: String, default: '' } })
const typed = defineModel({ type: [Number, String], required: true })
const t = words({
  en: {
    label: 'Context size, in tokens',
    known: 'The server has {found}. Chats will use {used}.',
    unknown: 'The server does not say how much it has. {where} Chats will now use {used}.',
    empty: 'Automatic',
    bad: 'A whole number from 4,096 to 10,000,000.',
    where: 'Enter the number that the server was started with, for example after -c, --ctx-size, --max-model-len or --context-length.',
    ollama: 'Enter the number that "ollama ps" shows under CONTEXT while the model is loaded.',
    studio: 'Enter the number that LM Studio shows in My Models, behind the gear of this model.',
    tokens: '{n} tokens',
  },
  ko: {
    label: '컨텍스트 크기(토큰)',
    known: '서버가 가진 양은 {found}이고, 채팅은 {used}을 씁니다.',
    unknown: '서버가 컨텍스트 크기를 알려 주지 않습니다. {where} 지금대로면 채팅은 {used}을 씁니다.',
    empty: '자동',
    bad: '4,096부터 10,000,000까지의 정수를 넣으세요.',
    where: '서버를 켤 때 정한 수를 넣으세요. 예를 들어 -c, --ctx-size, --max-model-len, --context-length 뒤에 있는 수입니다.',
    ollama: '모델이 켜져 있을 때 "ollama ps"의 CONTEXT 칸에 나오는 수를 넣으세요.',
    studio: 'LM Studio의 My Models에서 이 모델의 톱니바퀴를 누르면 나오는 수를 넣으세요.',
    tokens: '{n}토큰',
  },
})
const tokens = (n) => t('tokens', { n: n.toLocaleString(language.value) })
const hint = computed(() => {
  const used = tokens(usedWindow(Number(typed.value) || null, props.found))
  if (props.found) return t('known', { found: tokens(props.found), used })
  return t('unknown', { used, where: t({ Ollama: 'ollama', 'LM Studio': 'studio' }[props.kind] ?? 'where') })
})
</script>

<template>
  <Field v-slot="{ id, invalid, described }" :label="t('label')" :hint="hint" :error="windowFits(typed) ? '' : t('bad')">
    <input :id="id" v-model.number="typed" class="input numbers" type="number" min="4096" step="1024" :placeholder="t('empty')" :aria-invalid="invalid" :aria-describedby="described" />
  </Field>
</template>
