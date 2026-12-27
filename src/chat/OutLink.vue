<script setup>
// A link in a text of the model. It never opens inside the app's own window.
import { inject } from 'vue'
import { isHere } from '../browser/addresses.js'
import { openOutside } from '../host.js'
import { attempt } from '../store.js'

const props = defineProps({ to: { type: String, required: true } })
const chat = inject('chat', null)

function go() {
  // A page that runs on this computer is what the chat works on, so it opens next to it.
  if (isHere(props.to) && chat) chat.show({ pane: 'browser', url: props.to, chat: chat.id })
  else attempt(() => openOutside(props.to))
}
</script>

<template>
  <!-- The title shows where it really leads. -->
  <a :href="to" :title="to" rel="noreferrer" @click.prevent="go" @auxclick.prevent @dragstart.stop><slot /></a>
</template>
