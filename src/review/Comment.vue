<script setup>
// A comment under the lines it is about: `open` while it is being written.
import { Pencil, Trash2 } from '../ui/icons.js'
import { onMounted, useTemplateRef, watch } from 'vue'
import Button from '../ui/Button.vue'
import { words } from '../words.js'

const props = defineProps({ item: { type: Object, required: true }, open: Boolean, lost: Boolean })
const emit = defineEmits(['save', 'cancel', 'edit', 'drop'])
const note = defineModel('note', { type: String })
const t = words({
  en: { say: 'What should change here?', cancel: 'Cancel', add: 'Add comment', edit: 'Edit the comment', drop: 'Delete the comment', moved: 'These lines are different now:' },
  ko: { say: '여기를 어떻게 고칠까요?', cancel: '취소', add: '댓글 달기', edit: '댓글 고치기', drop: '댓글 지우기', moved: '이 줄은 그 사이에 바뀌었습니다:' },
})
const field = useTemplateRef('field')
const focus = () => field.value?.focus({ preventScroll: true })
onMounted(focus)
watch(() => props.open, focus, { flush: 'post' })
</script>

<template>
  <div class="comment">
    <template v-if="lost">
      <p class="muted caption">{{ t('moved') }}</p>
      <pre class="muted">{{ item.text }}</pre>
    </template>
    <template v-if="open">
      <textarea ref="field" v-model="note" class="input" rows="2" :aria-label="t('say')" :placeholder="t('say')" @keydown.ctrl.enter="emit('save')" @keydown.escape.stop="emit('cancel')" />
      <div class="buttons">
        <Button size="small" kind="quiet" @click="emit('cancel')">{{ t('cancel') }}</Button>
        <Button size="small" title="Ctrl+Enter" :disabled="!note.trim()" @click="emit('save')">{{ t('add') }}</Button>
      </div>
    </template>
    <div v-else class="said">
      <p>{{ item.note }}</p>
      <Button size="small" kind="quiet" :icon="Pencil" :label="t('edit')" @click="emit('edit')" />
      <Button size="small" kind="quiet" :icon="Trash2" :label="t('drop')" @click="emit('drop')" />
    </div>
  </div>
</template>

<style scoped>
.comment {
  display: grid;
  gap: var(--space-8);
  max-width: 560px;
  margin: var(--space-8) var(--space-16);
  padding: var(--space-8);
  border: 0;
  outline: var(--border-thin) solid var(--color-border-control);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-12);
  background: var(--color-raised);
  font: var(--text-ui);
}

.buttons {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-8);
}

.said {
  display: flex;
  gap: var(--space-4);
  align-items: flex-start;
}

.said p {
  flex: 1;
  min-width: 0;
  padding: var(--space-4) var(--space-8);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

pre {
  max-height: 80px;
  overflow: hidden;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
