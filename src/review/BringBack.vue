<script setup>
// Brings the work of a copy into the original folder. It first shows what would come over.
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { open } from '../layout/layout.js'
import { nameOf } from '../projects/projects.js'
import { state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'

/** `path` is the folder of the copy or one in it, `chat` the chat that works there. */
const props = defineProps({ path: { type: String, required: true }, chat: { type: String, default: '' } })
const emit = defineEmits(['close'])
const t = words({
  en: {
    title: 'Bring the work back',
    loading: 'Looking at the copy …',
    again: 'Look again',
    nothing: 'There is nothing in the copy that is not already on {into}.',
    what: 'These files come into the folder {folder}, onto the branch {into}. Nothing is sent to a server.',
    message: 'Message for the commit',
    commit: 'Not everything in the copy is committed yet. That happens first, with this message.',
    blocked: 'These files have changes in the original folder that are not committed. Commit them there or undo them, then look again.',
    staged: 'These files are staged in the original folder. They have nothing to do with the copy, but Git brings nothing in before they are committed there or taken off the stage. Do that, then look again.',
    both: 'These files were changed in the copy and in the original folder, in the same places. The original folder is as it was. The work is still in the copy.',
    solve: 'Let the chat solve it',
    task: 'Merge the branch {into} into the branch you are on, and solve the conflicts in these files: {files}. Keep what both sides wanted. Then commit.',
    go: 'Bring back',
    done: 'The work is in the folder {folder} now. The copy stays until you remove it.',
    cancel: 'Cancel',
    close: 'Close',
    added: 'lines added',
    removed: 'lines removed',
  },
  ko: {
    title: '원래 폴더로 가져오기',
    loading: '워크트리를 살펴보고 있습니다 …',
    again: '다시 보기',
    nothing: '워크트리의 내용이 모두 {into}에 이미 있습니다.',
    what: '이 파일들을 {folder} 폴더의 {into} 브랜치로 가져옵니다. 서버로는 아무것도 보내지 않습니다.',
    message: '커밋 메시지',
    commit: '워크트리에 아직 커밋하지 않은 내용이 있습니다. 이 메시지로 먼저 커밋합니다.',
    blocked: '원래 폴더에 커밋하지 않은 내용이 있는 파일입니다. 거기서 커밋하거나 되돌린 다음 다시 보세요.',
    staged: '원래 폴더에서 스테이지에 올려 둔 파일입니다. 워크트리와는 상관없지만, 커밋하거나 스테이지에서 내리기 전에는 Git이 아무것도 가져오지 못합니다. 그렇게 한 다음 다시 보세요.',
    both: '워크트리와 원래 폴더에서 같은 곳을 다르게 고친 파일입니다. 원래 폴더는 그대로 두었습니다. 작업한 내용은 워크트리에 있습니다.',
    solve: '채팅에 맡기기',
    task: '{into} 브랜치를 지금 브랜치에 병합하고, 이 파일들의 충돌을 해결해 주세요: {files}. 양쪽에서 하려던 것을 모두 살려 주세요. 그다음 커밋해 주세요.',
    go: '가져오기',
    done: '이제 {folder} 폴더에 있습니다. 워크트리는 지우기 전까지 남아 있습니다.',
    cancel: '취소',
    close: '닫기',
    added: '줄 추가',
    removed: '줄 삭제',
  },
})

/** What would come over, see `Incoming` in src-tauri/wire/src/work.rs. */
const work = ref(null)
const problem = ref('')
const message = ref(state.cards[props.chat]?.title ?? '')
/** Files that both sides have changed. */
const both = ref([])
const busy = ref(false)
const done = ref(false)

async function look() {
  problem.value = ''
  both.value = []
  try {
    work.value = await ask('work', 'incoming', { path: props.path })
  } catch (error) {
    problem.value = error.message
  }
}
look()

const values = computed(() => ({ folder: nameOf(work.value.folder), into: work.value.into }))
/** What keeps it from happening: names of texts and the files. */
const stops = computed(() => {
  const inFolder = ['blocked', 'staged'].map((name) => [name, work.value?.[name] ?? []]).filter(([, files]) => files.length)
  return inFolder.length || !both.value.length ? inFolder : [['both', both.value]]
})
/** Lists of files with the words above each. */
const lists = computed(() => (stops.value.length ? stops.value.map(([name, paths]) => [name, paths.map((path) => ({ path }))]) : [[work.value.files.length ? 'what' : 'nothing', work.value.files]]))
const ready = computed(() => work.value?.files.length > 0 && !stops.value.length && !done.value)

async function go() {
  busy.value = true
  try {
    const found = await ask('work', 'bring_back', { path: props.path, message: message.value })
    if (found) await look()
    both.value = found ?? []
    done.value = !found
  } catch (error) {
    problem.value = error.message
  }
  busy.value = false
}

async function solve() {
  busy.value = true
  try {
    await ask('chat', 'send', { chat: props.chat, text: t('task', { ...values.value, files: both.value.join(', ') }), when: 'after' })
    open({ pane: 'chat', chat: props.chat })
    emit('close')
  } catch (error) {
    problem.value = error.message
  }
  busy.value = false
}
</script>

<template>
  <Dialog :title="t('title')" @close="emit('close')">
    <Banner v-if="problem" tone="danger" :text="problem" />
    <p v-if="!work && !problem" class="muted" role="status">{{ t('loading') }}</p>
    <template v-if="work">
      <p v-if="done" role="status">{{ t('done', values) }}</p>
      <template v-for="[name, files] in lists" v-else :key="name">
        <p :role="name === 'both' ? 'alert' : null">{{ t(name, values) }}</p>
        <ul v-if="files.length" tabindex="0">
          <li v-for="file in files" :key="file.path">
            <code class="path">{{ file.path }}</code>
            <span v-if="file.added" class="plus numbers caption" :title="t('added')">+{{ file.added }}</span>
            <span v-if="file.removed" class="minus numbers caption" :title="t('removed')">−{{ file.removed }}</span>
          </li>
        </ul>
      </template>
      <Field v-if="ready && work.open" v-slot="{ id, described }" :label="t('message')" :hint="t('commit')">
        <input :id="id" v-model="message" class="input" :aria-describedby="described" />
      </Field>
    </template>
    <template #actions>
      <Button @click="emit('close')">{{ t(ready ? 'cancel' : 'close') }}</Button>
      <Button v-if="problem || (stops.length && !both.length)" @click="look">{{ t('again') }}</Button>
      <Button v-else-if="both.length && chat" kind="primary" :busy="busy" @click="solve">{{ t('solve') }}</Button>
      <Button v-if="ready && !problem" kind="primary" :busy="busy" :disabled="work.open && !message.trim()" @click="go">{{ t('go') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
ul {
  max-height: 240px;
  padding: 0;
  overflow: auto;
  list-style: none;
}

li {
  display: flex;
  align-items: baseline;
  gap: var(--space-8);
}

.path {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.plus {
  color: var(--color-success);
}

.minus {
  color: var(--color-danger);
}
</style>
