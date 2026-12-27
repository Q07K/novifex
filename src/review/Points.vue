<script setup>
// The checkpoints of a chat. Going back to one asks first, because it changes files.
import { ChevronRight, History } from '../ui/icons.js'
import { computed, ref } from 'vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { language, words } from '../words.js'

const props = defineProps({ points: { type: Array, required: true }, disabled: Boolean })
const emit = defineEmits(['restore'])
const t = words({
  en: {
    title: 'Checkpoints',
    before: 'Before: {title}',
    undone: 'Before files were put back',
    files: 'Before these were put back: {files}',
    question: 'Go back to this checkpoint?',
    what: 'The files that this chat changed go back to how they were at {at}. The conversation stays as it is.',
    safe: 'How the files are now becomes a checkpoint too, so you can return.',
    cancel: 'Cancel',
    go: 'Go back',
    hint: 'Not included: folders that .gitignore names or that programs fill, like node_modules, and files larger than 32 MB. Single files that .gitignore names, like .env, are included up to 1 MB. Of pictures and other files that are not text, the oldest copies go when all take more than 2 GB. Checkpoints go away 30 days after the last change.',
  },
  ko: {
    title: '체크포인트',
    before: '이 메시지 전: {title}',
    undone: '파일을 되돌리기 전',
    files: '이 파일을 되돌리기 전: {files}',
    question: '이 체크포인트로 돌아갈까요?',
    what: '이 채팅이 바꾼 파일을 {at}의 상태로 되돌립니다. 대화는 그대로 남습니다.',
    safe: '지금 상태도 체크포인트로 남으니 다시 돌아올 수 있습니다.',
    cancel: '취소',
    go: '돌아가기',
    hint: '.gitignore에 적힌 폴더, node_modules처럼 프로그램이 채우는 폴더, 32MB가 넘는 파일은 들어 있지 않습니다. .env처럼 .gitignore에 적힌 파일 하나하나는 1MB까지 들어 있습니다. 그림처럼 텍스트가 아닌 파일의 사본은 모두 합쳐 2GB가 넘으면 오래된 것부터 지웁니다. 마지막으로 바뀌고 30일이 지나면 체크포인트가 사라집니다.',
  },
})
const newest = computed(() => props.points.toReversed())
const picked = ref(null)
const MOST = 5
function name({ title, files }) {
  if (title) return t('before', { title })
  if (!files) return t('undone')
  // There can be thousands.
  const more = files.length > MOST ? ` +${files.length - MOST}` : ''
  return t('files', { files: files.slice(0, MOST).join(', ') + more })
}
function time(at) {
  const today = new Date(at).toDateString() === new Date().toDateString()
  return new Intl.DateTimeFormat(language.value, today ? { hour: 'numeric', minute: '2-digit', second: '2-digit' } : { month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(at)
}
function go() {
  emit('restore', picked.value)
  picked.value = null
}
</script>

<template>
  <details v-if="points.length">
    <summary><ChevronRight :size="16" aria-hidden="true" />{{ t('title') }} <span class="muted numbers">{{ points.length }}</span></summary>
    <button v-for="point in newest" :key="point.id" type="button" class="row" :title="name(point)" :disabled="disabled" @click="picked = point">
      <History :size="16" aria-hidden="true" />
      <span class="what"><span class="clip">{{ name(point) }}</span><span class="muted caption numbers">{{ time(point.at) }}</span></span>
    </button>
    <p class="muted caption">{{ t('hint') }}</p>
    <Dialog v-if="picked" :title="t('question')" @close="picked = null">
      <p><b>{{ name(picked) }}</b></p>
      <p>{{ t('what', { at: time(picked.at) }) }}</p>
      <p class="muted">{{ t('safe') }}</p>
      <template #actions>
        <Button @click="picked = null">{{ t('cancel') }}</Button>
        <Button kind="primary" @click="go">{{ t('go') }}</Button>
      </template>
    </Dialog>
  </details>
</template>

<style scoped>
summary {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: var(--space-8);
  border-radius: var(--radius-4);
  font-weight: var(--weight-medium);
  cursor: pointer;
}

.what {
  display: grid;
  min-width: 0;
  padding-block: var(--space-4);
}

svg {
  flex: none;
}

details > p {
  padding: var(--space-8);
}

b {
  font-weight: var(--weight-medium);
  overflow-wrap: anywhere;
}
</style>
