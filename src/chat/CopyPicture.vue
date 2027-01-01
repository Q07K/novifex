<script setup>
import { Check, Copy } from '../ui/icons.js'
import { ref } from 'vue'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { copyPicture } from './file-of.js'
import { t } from './texts.js'

const props = defineProps({ picture: { type: Object, required: true }, small: Boolean })
const copied = ref(false)

const copy = () => attempt(async () => {
  await copyPicture(props.picture)
  copied.value = true
  setTimeout(() => (copied.value = false), 1500)
})
</script>

<template>
  <Button kind="quiet" :size="small ? 'small' : 'medium'" :icon="copied ? Check : Copy" :label="t(copied ? 'copied' : 'copy')" @click="copy" />
</template>
