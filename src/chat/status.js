// What a chat is doing now, in words.
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { fromEngine } from '../engine-words.js'
import { isSilent } from './silence.js'
import { lasting, t } from './texts.js'

const WORKING = ['in_line', 'reading', 'retrying', 'writing', 'running', 'asking']
export const isWorking = (card) => WORKING.includes(card?.state)
/** Also when another program works on it. */
export const isInWork = (card) => isWorking(card) || card?.state === 'elsewhere'

/** `view` is a getter of a View, or of undefined. */
export function useStatus(view) {
  const now = ref(Date.now())
  // The engine does not say when a state began. For a chat that is opened in the middle, its last line is close enough.
  const since = ref(0)
  const state = computed(() => view()?.card.state)
  watch(state, (_, before) => (since.value = now.value = before ? Date.now() : (view()?.card.changed ?? Date.now())), { immediate: true })
  const heard = ref(0)
  watch(() => [state.value, view()?.items.length, view()?.draft.text.length, view()?.draft.thinking.length].join(), () => (heard.value = Date.now()), { immediate: true })
  const clock = setInterval(() => working.value && (now.value = Date.now()), 1000)
  onBeforeUnmount(() => clearInterval(clock))

  const working = computed(() => WORKING.includes(state.value))
  const text = computed(() => {
    const { draft } = view() ?? {}
    if (state.value === 'writing' && draft.thinking && !draft.text && !draft.tools.length) return t('thinking')
    return state.value === 'running' ? t('runningTool') : t(state.value ?? 'ready')
  })
  const time = computed(() => lasting(now.value - since.value))
  /** What is wrong right now: why the engine tries again, or that nothing arrives. */
  const trouble = computed(() => {
    const { trouble, card, draft } = view() ?? {}
    if (trouble) return fromEngine(trouble)
    // The engine itself says when our own model server is silent. Of another program it does not know.
    return card?.guest && isSilent(state.value, draft, now.value - heard.value) ? t('silent') : ''
  })
  return { working, text, time, trouble }
}
