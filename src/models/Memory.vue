<script setup>
import { NotebookPen, Pencil, Plus, Trash2 } from '../ui/icons.js'
import { computed, ref, watch } from 'vue'
import { ask } from '../engine.js'
import { unsavedWhile } from '../layout/unsaved.js'
import { foldersIn, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Field from '../ui/Field.vue'
import { language, words } from '../words.js'
import FolderChoice from './FolderChoice.vue'
import Group from './Group.vue'
import { save } from './save.js'
import { noteName, notesForModel } from './values.js'

const t = words({
  en: {
    memory: 'Notes for later chats',
    memory_text: 'Small models forget everything when a chat ends. With notes, new chats in the same folder start with what earlier ones found out.',
    on: 'Start new chats with the notes of their folder',
    on_text: 'The model may also suggest notes. You see each one before it is saved.',
    on_unasked: 'The model may also save notes itself. You are not asked first, because of your choice under "Permissions".',
    notes: 'Notes of a folder',
    add: 'New note',
    choose: 'Choose a folder to see its notes.',
    empty: 'No notes yet',
    empty_text: 'Good notes are short facts that took effort to find, for example how the tests are started.',
    cost: 'About {n} tokens in every new chat of this folder.',
    off: 'Notes are switched off, so new chats do not get them.',
    long: 'All notes together are too long. Only about the first {share} % is sent, so shorten or delete some.',
    edit: 'Change',
    remove: 'Delete',
    name: 'Name',
    name_hint: 'Saved as "{name}".',
    name_empty: 'The note needs a name with letters or digits.',
    name_taken: 'There is already a note with this name.',
    text: 'Text',
    save: 'Save',
    cancel: 'Cancel',
    remove_title: 'Delete this note?',
    remove_text: '"{name}" will be gone. You cannot get it back.',
    changed: 'Changed on {date}',
  },
  ko: {
    memory: '다음 채팅에 남기는 메모',
    memory_text: '모델은 채팅이 끝나면 모두 잊습니다. 메모를 쓰면 같은 폴더의 새 채팅이 앞에서 알아낸 것을 알고 시작합니다.',
    on: '새 채팅을 그 폴더의 메모와 함께 시작하기',
    on_text: '모델이 메모를 제안할 수도 있습니다. 저장하기 전에 늘 먼저 보여 줍니다.',
    on_unasked: '모델이 메모를 직접 남길 수도 있습니다. "권한"에서 고른 대로, 저장하기 전에 묻지 않습니다.',
    notes: '폴더의 메모',
    add: '새 메모',
    choose: '폴더를 고르면 메모가 보입니다.',
    empty: '메모가 없습니다',
    empty_text: '테스트를 켜는 법처럼 알아내기 어려웠던 사실을 짧게 적으면 좋습니다.',
    cost: '이 폴더에서 새 채팅을 할 때마다 약 {n}토큰을 씁니다.',
    off: '메모가 꺼져 있어서 새 채팅에 전하지 않습니다.',
    long: '메모가 모두 합쳐 너무 깁니다. 앞에서부터 약 {share}%만 전하니 줄이거나 지워 주세요.',
    edit: '고치기',
    remove: '지우기',
    name: '이름',
    name_hint: '"{name}"(으)로 저장됩니다.',
    name_empty: '이름에 글자나 숫자가 있어야 합니다.',
    name_taken: '같은 이름의 메모가 이미 있습니다.',
    text: '내용',
    save: '저장',
    cancel: '취소',
    remove_title: '이 메모를 지울까요?',
    remove_text: '"{name}" 메모가 사라집니다. 되돌릴 수 없습니다.',
    changed: '{date}에 바뀜',
  },
})

const unasked = computed(() => state.settings.values.mode === 'all')
const on = computed({ get: () => state.settings.values.memory, set: (memory) => save({ memory }) })
const folder = ref(foldersIn(state.cards)[0] ?? '')
const notes = ref(null)
const problem = ref('')
/** The note that is written: { old, name, text }. */
const open = ref(null)
let before = ''
unsavedWhile(() => open.value && JSON.stringify(open.value) !== before)
const removing = ref(null)
const tried = ref(false)

watch(
  folder,
  async (wanted) => {
    notes.value = null
    open.value = null
    problem.value = ''
    if (!wanted) return
    try {
      const list = await ask('settings', 'memories', { folder: wanted })
      if (wanted === folder.value) notes.value = list
    } catch (error) {
      problem.value = error.message
    }
  },
  { immediate: true },
)

const cost = computed(() => notesForModel(notes.value ?? []))
const name = computed(() => noteName(open.value?.name ?? ''))
const nameError = computed(() => {
  if (!name.value) return tried.value ? t('name_empty') : ''
  return name.value !== open.value.old && notes.value.some((note) => note.name === name.value) ? t('name_taken') : ''
})
const date = (ms) => new Date(ms).toLocaleDateString(language.value, { dateStyle: 'medium' })
const put = async (name, text) => (notes.value = await ask('settings', 'save_memory', { folder: folder.value, name, text }))

function write(note) {
  tried.value = false
  open.value = note ? { old: note.name, name: note.name, text: note.text.trim() } : { old: '', name: '', text: '' }
  before = JSON.stringify(open.value)
}

async function saveNote() {
  tried.value = true
  if (!name.value || nameError.value || !open.value.text.trim()) return
  const { old, text } = open.value
  const done = await save(async () => {
    await put(name.value, text)
    if (old && old !== name.value) await put(old, '')
  })
  if (done) open.value = null
}

async function remove() {
  const { name } = removing.value
  removing.value = null
  await save(() => put(name, ''))
}
</script>

<template>
  <Group :title="t('memory')" :text="t('memory_text')" :from="state.settings.from.memory">
    <Check v-model="on" class="on">{{ t('on') }}<span class="muted text">{{ t(unasked ? 'on_unasked' : 'on_text') }}</span></Check>
  </Group>

  <Group :title="t('notes')">
    <FolderChoice v-model="folder" />
    <Banner v-if="problem" tone="danger" :text="problem" />
    <p v-else-if="!folder" class="muted">{{ t('choose') }}</p>
    <template v-else-if="notes">
      <Empty v-if="!notes.length" :icon="NotebookPen" :title="t('empty')" :text="t('empty_text')"><Button :icon="Plus" @click="write()">{{ t('add') }}</Button></Empty>
      <template v-else>
        <Banner v-if="!cost.fits" tone="warning" :text="t('long', { share: Math.round(cost.share * 100) })" />
        <div class="line">
          <p class="muted">{{ on ? t('cost', { n: cost.tokens.toLocaleString(language) }) : t('off') }}</p>
          <Button :icon="Plus" @click="write()">{{ t('add') }}</Button>
        </div>
        <ul>
          <li v-for="note in notes" :key="note.name" class="note">
            <div class="line">
              <h3>{{ note.name }}</h3>
              <Button kind="quiet" size="small" :icon="Pencil" :label="`${t('edit')}: ${note.name}`" @click="write(note)" />
              <Button kind="quiet" size="small" :icon="Trash2" :label="`${t('remove')}: ${note.name}`" @click="removing = note" />
            </div>
            <p class="content">{{ note.text.trim() }}</p>
            <p class="muted caption">{{ t('changed', { date: date(note.at) }) }}</p>
          </li>
        </ul>
      </template>
    </template>
  </Group>

  <Dialog v-if="open" :title="open.old ? t('edit') : t('add')" @close="open = null">
    <form id="note" class="form" @submit.prevent="saveNote">
      <Field v-slot="{ id, invalid, described }" :label="t('name')" :hint="name && name !== open.name ? t('name_hint', { name }) : ''" :error="nameError">
        <input :id="id" v-model="open.name" class="input" autofocus maxlength="60" :aria-invalid="invalid" :aria-describedby="described" />
      </Field>
      <Field v-slot="{ id }" :label="t('text')">
        <textarea :id="id" v-model="open.text" class="input" rows="6" />
      </Field>
    </form>
    <template #actions>
      <Button @click="open = null">{{ t('cancel') }}</Button>
      <Button kind="primary" type="submit" form="note" :disabled="!open.text.trim()">{{ t('save') }}</Button>
    </template>
  </Dialog>
  <Dialog v-if="removing" :title="t('remove_title')" @close="removing = null">
    <p>{{ t('remove_text', { name: removing.name }) }}</p>
    <template #actions>
      <Button @click="removing = null">{{ t('cancel') }}</Button>
      <Button kind="danger" @click="remove">{{ t('remove') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.on {
  align-items: start;
}

.on :deep(input) {
  margin-top: var(--space-2);
}

.text {
  display: block;
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}

.line > :first-child {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

ul {
  display: grid;
  gap: var(--space-8);
  padding: 0;
  list-style: none;
}

.note {
  display: grid;
  gap: var(--space-4);
  padding-block: var(--space-12);
  border-top: var(--border-thin) solid var(--color-border);
}

.content {
  max-height: 240px;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.form {
  display: grid;
  gap: var(--space-16);
}
</style>
