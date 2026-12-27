<script setup>
// A diagram or a page from a block of code, drawn behind the lock of design/Frame.vue. It is only there while somebody can
// see it: each one is a page of its own with all its scripts.
import { computed, onBeforeUnmount, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { toPage } from '../design/page.js'
import Stage from '../design/Stage.vue'
import { problemOf } from '../design/texts.js'
import { state } from '../store.js'
import { useSeen } from './file-of.js'
import { t } from './texts.js'

const props = defineProps({
  /** "mermaid" or "html" */
  kind: { type: String, required: true },
  text: { type: String, required: true },
  /** Fills the space it is given, instead of being as high as what it shows. */
  large: Boolean,
})
/** The number of the wrong line of a diagram, or 0 */
const emit = defineEmits(['wrong'])

const [LOWEST, HIGHEST] = [80, 480]
const root = useTemplateRef('root')
const near = useSeen(root, '150%')
const page = shallowRef('')
/** What the page says of itself. Until then it gets a middle one. */
const tall = ref(0)
const height = computed(() => (props.large ? 'auto' : `${tall.value ? Math.min(HIGHEST, Math.max(LOWEST, tall.value)) : 320}px`))
const problem = ref('')

watch(() => near.value && props.text, async (text) => {
  problem.value = ''
  page.value = text ? await toPage(props.kind, text) : ''
}, { immediate: true })

function hear(message) {
  if (message.tall && !props.large) tall.value = message.tall
  if (!message.problem) return
  if (props.kind === 'mermaid') emit('wrong', Number(/line (\d+)/.exec(message.problem)?.[1] ?? 0))
  else problem.value ||= /^Blocked: /.test(message.problem) ? t('pageBlocked') : t('pageError', { text: problemOf(message.problem) })
}

const system = matchMedia('(prefers-color-scheme: dark)')
const isSystemDark = ref(system.matches)
const follow = () => (isSystemDark.value = system.matches)
system.addEventListener('change', follow)
onBeforeUnmount(() => system.removeEventListener('change', follow))
const dark = computed(() => {
  const theme = state.settings.values.screen?.theme
  return theme ? theme === 'dark' : isSystemDark.value
})
</script>

<template>
  <div class="shown" :class="{ large }">
    <div ref="root" :style="{ height }" :aria-busy="!page"><Stage v-if="page" :page="page" :title="t(kind === 'mermaid' ? 'diagram' : 'page')" :dark="dark" @said="hear" /></div>
    <p v-if="problem" class="caption muted" role="status">{{ problem }}</p>
  </div>
</template>

<style scoped>
.shown {
  min-width: 0;
}

.large {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  height: 100%;
}

p {
  padding: var(--space-4) var(--space-12) var(--space-8);
}
</style>
