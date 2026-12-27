<script setup>
// Shows a page that a model wrote, locked away from the app. public/frame.html says how.
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { counter, heard } from './heard.js'

const props = defineProps({
  /** The whole page as text. A new text starts a new page. */
  page: { type: String, required: true },
  title: { type: String, required: true },
  dark: Boolean,
})
/** Messages of the page as heard.js lets them through, and {flood: true} when it was cut off. */
const emit = defineEmits(['said'])
const frame = useTemplateRef('frame')
/** Without the frame, the page and all it does is gone. */
const cut = ref(false)
/** Counts the frames. A page that hangs would never look at the next one, so each gets a frame of its own. */
const turn = ref(0)
let full = counter()

function again() {
  turn.value++
  cut.value = false
  full = counter()
}
/** The page has no address of its own that could be named here, so "*" it is. Nothing secret is ever sent. */
const tell = (message) => frame.value?.contentWindow.postMessage(message, '*')

function hear({ source, data }) {
  const shown = frame.value?.contentWindow
  // The page inside can also speak to the app directly. Nobody listens to that, but it takes just as much time.
  if (!shown || (source !== shown && !(shown.length && source === shown[0]))) return
  if (full(performance.now())) {
    cut.value = true
    return emit('said', { flood: true })
  }
  if (source !== shown) return
  if (data?.ready === true) return tell({ page: props.page })
  const message = heard(data)
  if (message) emit('said', message)
}

onMounted(() => window.addEventListener('message', hear))
onBeforeUnmount(() => window.removeEventListener('message', hear))
watch(() => props.page, again)
defineExpose({ tell, again })
</script>

<template>
  <!-- The page sees the color-scheme of this element as the choice of the system. -->
  <iframe v-if="!cut" :key="turn" ref="frame" sandbox="allow-scripts" src="/frame.html" :title="title" :style="{ colorScheme: dark ? 'dark' : 'light' }" />
</template>

<style scoped>
iframe {
  display: block;
  width: 100%;
  height: 100%;
  border: 0;
  background: Canvas;
}
</style>
