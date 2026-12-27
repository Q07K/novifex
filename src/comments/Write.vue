<script setup>
// The field of a comment. Enter puts it into the message box, where more can join it. Ctrl+Enter sends all of that.
import { computed, useTemplateRef } from 'vue'
import Button from '../ui/Button.vue'
import { t } from './words.js'

const props = defineProps({
  label: { type: String, required: true },
  /** The name of the chat, or '' if there is none. */
  chat: { type: String, default: '' },
  /** Why the chat cannot do what the comment says. */
  hint: { type: String, default: '' },
  /** How much is in the message box already, beside this. */
  others: { type: Number, default: 0 },
  /** This is there already, too. More words change it. */
  isIn: Boolean,
  busy: Boolean,
  /** There is nothing to comment on any more. */
  blocked: Boolean,
  /** Something can go along without any words about it. */
  plain: Boolean,
})
/** "post" has the words, which can be '', and whether everything is sent now. */
const emit = defineEmits(['post'])
const text = defineModel('text', { type: String, default: '' })
const field = useTemplateRef('field')
const focus = () => field.value?.focus({ preventScroll: true })
defineExpose({ focus })

const all = computed(() => props.others + (props.isIn || text.value.trim() ? 1 : 0))
const canPost = (now) => Boolean(text.value.trim()) || (now ? all.value > 0 : props.plain)
function post(now = false) {
  if (!canPost(now)) return focus()
  if (!props.busy && !props.blocked) emit('post', text.value.trim(), now)
}
function enter(event) {
  // While a Korean letter is being put together, Enter finishes the letter.
  if (event.shiftKey || event.isComposing || event.keyCode === 229) return
  event.preventDefault()
  post(Boolean(props.chat) && (event.ctrlKey || event.metaKey))
}
</script>

<template>
  <div class="write">
    <textarea ref="field" v-model="text" class="input" rows="2" :aria-label="label" :placeholder="label" @keydown.enter="enter" />
    <p class="caption muted" :class="{ clip: chat && !hint }" :title="chat">{{ hint || (chat ? t('goesTo', { chat }) : t('goesToNew')) }}</p>
    <div class="end">
      <Button v-if="chat" size="small" :title="t('sendNowKey')" :busy="busy" :disabled="blocked" @click="post(true)">{{ all > 1 ? t('sendAll', { n: all }) : t('sendNow') }}</Button>
      <Button size="small" kind="primary" :title="t('collectKey')" :disabled="blocked || busy" @click="post()">{{ t('collect') }}</Button>
    </div>
  </div>
</template>

<style scoped>
.write {
  display: grid;
  gap: var(--space-8);
}

textarea {
  height: auto;
  max-height: 160px;
  padding: var(--space-8);
  resize: none;
  field-sizing: content;
}

.end {
  display: flex;
  justify-content: end;
  gap: var(--space-8);
}
</style>
