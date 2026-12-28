<script setup>
// How many requests the server gets at the same time. Empty means one.
import { useTemplateRef } from 'vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { atOnceFits } from './values.js'

/** `found` is how many the server can take, if that is known. */
defineProps({ found: { type: Number, default: null } })
const typed = defineModel({ type: [Number, String], required: true })
const t = words({
  en: {
    label: 'Requests at the same time',
    hint: 'With more than 1, several chats work at the same time, but each one gets slower.',
    most: 'The server can take {found}. With more than 1, several chats work at the same time, but each one gets slower.',
    bad: 'A whole number from 1 to 64.',
  },
  ko: {
    label: '동시에 보내는 요청',
    hint: '2 이상이면 여러 채팅이 함께 일하지만 하나하나는 느려집니다.',
    most: '서버는 {found}개까지 받습니다. 2 이상이면 여러 채팅이 함께 일하지만 하나하나는 느려집니다.',
    bad: '1부터 64까지의 정수를 넣으세요.',
  },
})
const input = useTemplateRef('input')
defineExpose({ focus: () => input.value.focus() })
</script>

<template>
  <Field v-slot="{ id, invalid, described }" :label="t('label')" :hint="t(found ? 'most' : 'hint', { found })" :error="atOnceFits(typed) ? '' : t('bad')">
    <input :id="id" ref="input" v-model.number="typed" class="input numbers" type="number" min="1" max="64" placeholder="1" :aria-invalid="invalid" :aria-describedby="described" />
  </Field>
</template>
