<script setup>
// Draws the menu of menu.js at its place. ui/Menu.vue hangs on a button, so an unseen spot stands in for one.
import { nextTick, onMounted, useTemplateRef, watch } from 'vue'
import Menu from '../ui/Menu.vue'
import { menu } from './menu.js'

const spot = useTemplateRef('spot')
const list = () => document.getElementById(spot.value.dataset.list)
onMounted(() => list().addEventListener('toggle', ({ newState }) => newState === 'closed' && (menu.of = '')))
watch(() => menu.count, async () => {
  await nextTick()
  list().hidePopover()
  list().showPopover()
})
</script>

<template>
  <Menu :label="menu.label" :items="menu.items">
    <template #button="{ props }"><span ref="spot" class="spot" :data-list="props.popovertarget" :style="[props.style, { left: `${menu.x}px`, top: `${menu.y}px` }]" /></template>
  </Menu>
</template>

<style scoped>
.spot {
  position: fixed;
}
</style>
