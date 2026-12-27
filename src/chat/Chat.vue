<script setup>
// Opens a chat and keeps it open while the pane is there. What it looks like is in Room.vue.
import { OctagonX } from '../ui/icons.js'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import Place from '../projects/Place.vue'
import { hold, state } from '../store.js'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Pane from '../ui/Pane.vue'
import Room from './Room.vue'
import { t } from './texts.js'

const props = defineProps({ at: { type: Object, required: true } })
const view = computed(() => state.chats[props.at.chat])
const card = computed(() => state.cards[props.at.chat])
const error = ref('')
const slow = ref(false)
let held
let timer

function enter() {
  held?.release()
  error.value = ''
  slow.value = false
  clearTimeout(timer)
  // Most chats open faster than anyone can read a word about it.
  timer = setTimeout(() => (slow.value = true), 300)
  held = hold(props.at.chat)
  held.ready.catch((failed) => (error.value = failed.message))
}
watch(() => props.at.chat, enter, { immediate: true })
onBeforeUnmount(() => {
  clearTimeout(timer)
  held.release()
})
</script>

<template>
  <Room v-if="view" :key="at.chat" :view="view" :at="at" />
  <Pane v-else :title="card?.title || t('chat')" :aria-busy="!error">
    <template #title><Place v-if="card" :folder="card.folder" /></template>
    <div v-if="error" class="error"><Empty :icon="OctagonX" :title="t('cannotOpen')" :text="error"><Button @click="enter">{{ t('again') }}</Button></Empty></div>
    <p v-else-if="slow" class="muted" role="status">{{ t('loading') }}</p>
  </Pane>
</template>

<style scoped>
.error {
  display: grid;
  height: 100%;
}

p {
  padding: var(--space-24);
}
</style>
