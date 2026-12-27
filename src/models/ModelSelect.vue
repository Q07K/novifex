<script setup>
// <ModelSelect v-model="pick" same="Same as the chat" />, where `pick` is { server, model }. `same` adds a first entry
// that stands for no choice of its own: { server: '', model: '' }.
import { computed, onMounted } from 'vue'
import { choices, look } from './choices.js'
import Select from '../ui/Select.vue'

defineProps({ same: { type: String, default: '' } })
const pick = defineModel({ type: Object, default: () => ({ server: '', model: '' }) })
const lists = computed(() => {
  const all = choices()
  const { server, model } = pick.value
  if (model && !all.some((l) => l.address === server && l.models.includes(model))) all.push({ address: server, models: [model] })
  return all.filter((list) => list.models.length)
})
const value = computed({
  get: () => (pick.value.model ? JSON.stringify([pick.value.server, pick.value.model]) : ''),
  set: (text) => {
    const [server, model] = text ? JSON.parse(text) : ['', '']
    pick.value = { server, model }
  },
})
onMounted(() => look())
</script>

<template>
  <Select v-model="value">
    <option v-if="same" value="">{{ same }}</option>
    <optgroup v-for="list in lists" :key="list.address" :label="list.address">
      <option v-for="model in list.models" :key="model" :value="JSON.stringify([list.address, model])">{{ model }}</option>
    </optgroup>
  </Select>
</template>
