<script setup>
// Hands the editor of the design to everything inside. Vue gives provided things only to components below.
import { provideEditor } from '@open-pencil/vue'
import Board from './Board.vue'

const props = defineProps({ session: { type: Object, required: true }, at: { type: Object, required: true } })
provideEditor(props.session.editor)
</script>

<template>
  <Board :session="session" :at="at" />
</template>
