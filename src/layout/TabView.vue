<script setup>
// What one tab shows. It is made when the tab is first seen, or before if something in it already runs. It stays alive until
// the tab closes, so that nothing in it is lost: what was written, the scroll place, a drawing. While it is hidden, the browser
// does not lay it out or draw it.
import { computed, nextTick, onErrorCaptured, provide, reactive, ref, useTemplateRef, watch } from 'vue'
import { panes } from '../panes.js'
import { tintOf } from '../projects/projects.js'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import { words } from '../words.js'
import { drag } from './drag.js'
import { rememberPlace } from './keyboard.js'
import { BAR } from './layout.js'
import { standing } from './spread.js'

const props = defineProps({
  /** { id, at, unsaved, begins } of layout.js. */
  tab: { type: Object, required: true },
  /** Its place, or undefined while another tab is in front. */
  box: { type: Object, default: undefined },
})

const t = words({
  en: { failed: 'This page could not be shown', retry: 'Try again' },
  ko: { failed: '이 화면을 보이지 못했습니다', retry: '다시 시도' },
})

// The browser pane draws over our page, so it has to make room while a tab is dragged.
const visible = computed(() => Boolean(props.box) && !(props.tab.at.pane === 'browser' && drag.at && drag.taken))
/** The forms in it that hold something unsaved, see unsaved.js. */
const unsaved = reactive(new Set())
watch(() => unsaved.size > 0, (now) => (props.tab.unsaved = now))
/** Every pane can use this: const tab = inject('tab'). `tab.shown` says whether it can be seen. */
const runs = ref(false)
watch(runs, (now) => (props.tab.runs = now))
provide('tab', reactive({ id: props.tab.id, shown: visible, unsaved, runs }))

/** For the spread of the colour of the tab, see style.css. */
const under = computed(() => {
  const at = standing[props.tab.id]
  return at && { '--shown-x': `${at.x}px`, '--shown-w': `${at.w}px` }
})

const made = ref(Boolean(props.tab.begins))
// After the page has loaded again, what a tab holds may go on without it.
panes[props.tab.at.pane].goesOn?.(props.tab.at).then((does) => does && (made.value = true), () => {})
const place = ref({})
watch(() => props.box, (box) => {
  if (!box) return
  made.value = true
  place.value = { left: `${box.x}px`, top: `${box.y + BAR + 1}px`, width: `${box.w}px`, height: `${box.h - BAR - 1}px` }
}, { immediate: true })

const view = useTemplateRef('view')
const problem = ref('')
const tries = ref(0)
onErrorCaptured((error) => {
  // Most errors happen in a click and leave the page as it is. Only a page that shows nothing is lost.
  nextTick(() => {
    if (!view.value?.firstElementChild) problem.value = error?.message || String(error)
  })
})
const retry = () => ((problem.value = ''), tries.value++)
</script>

<template>
  <!-- The outer one has its turn in the order of the keyboard, see Layout.vue. With a tabindex of its own, the browser would skip everything in it. -->
  <div class="spot" :class="{ asleep: !visible, own: tab.at.pane === 'browser' }" :style="{ ...place, ...tintOf(tab.at), ...under }">
    <div :id="`view-${tab.id}`" ref="view" class="view" role="tabpanel" tabindex="-1" :aria-labelledby="`tab-${tab.id}`" @focusin="$event.target !== view && rememberPlace(tab.id, $event.target)">
      <Empty v-if="problem" :title="t('failed')" :text="problem"><Button @click="retry">{{ t('retry') }}</Button></Empty>
      <component :is="panes[tab.at.pane].view" v-else-if="made" :key="tries" :at="tab.at" />
    </div>
  </div>
</template>

<style scoped>
.spot {
  position: absolute;
}

.view {
  height: 100%;
  overflow: clip;
  background: var(--color-canvas);
}

.view:focus-visible {
  outline: none;
}

.asleep {
  visibility: hidden;
  content-visibility: hidden;
}

/* The browser pane asks for its size to know where to draw. Without a box it has none. */
.asleep.own {
  display: none;
}
</style>
