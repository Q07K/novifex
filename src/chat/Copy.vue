<script setup>
import { Check, Copy } from '../ui/icons.js'
import { ref } from 'vue'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { t } from './texts.js'

const props = defineProps({ text: { type: String, required: true } })
const copied = ref(false)

const copy = () => attempt(async () => {
  await navigator.clipboard.writeText(props.text)
  copied.value = true
  setTimeout(() => (copied.value = false), 1500)
})
</script>

<template>
  <Button kind="quiet" size="small" :icon="copied ? Check : Copy" :label="t(copied ? 'copied' : 'copy')" @click="copy" />
</template>
