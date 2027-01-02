<script setup>
// The questions of the window: a new name for a chat, removing one, closing a tab with unsaved work, and those about a project.
import { computed, onMounted, ref, useTemplateRef } from 'vue'
import { ask } from '../engine.js'
import { programsOf } from '../panes.js'
import ProjectDelete from '../projects/ProjectDelete.vue'
import ProjectEdit from '../projects/ProjectEdit.vue'
import { keepWithout, nameOf } from '../projects/projects.js'
import { attempt, notice, state } from '../store.js'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { topOf, works } from './chats.js'
import { close, layout, open } from './layout.js'

const t = words({
  en: { rename: 'Rename the chat', name: 'Name', save: 'Rename', cancel: 'Cancel', remove: 'Remove this chat?', removeText: '"{title}" leaves the list and goes to the bin folder of the app. Nothing is erased, and files that it changed stay as they are.', removeWorks: 'It is still working and will be stopped.', removeMore: 'Its helpers and side questions go with it: {n}.', removeCopy: 'Its copy of {folder} stays. You find it in “Copies”, and there its work can be brought back or removed.', removeDo: 'Remove', removed: '“{title}” is in the bin.', back: 'Take that back', unsaved: 'Close without saving?', unsavedText: 'What you wrote or changed here is not saved yet. It is lost when the tab closes.', unsavedDo: 'Close anyway', runs: 'Close and stop the command?', runsText: 'Something is still running in this terminal. It stops when the tab closes.', runsNames: 'These programs end with it: {names}. What is not saved in them is lost.', runsDo: 'Stop and close' },
  ko: { rename: '채팅 이름 바꾸기', name: '이름', save: '바꾸기', cancel: '취소', remove: '이 채팅을 지울까요?', removeText: '"{title}" 채팅이 목록에서 빠지고 앱의 휴지통 폴더로 갑니다. 아주 지워지지는 않고, 이 채팅이 바꾼 파일도 그대로 남습니다.', removeWorks: '아직 일하는 중이라 멈추고 지웁니다.', removeMore: '도우미와 곁에서 물은 것 {n}개도 함께 갑니다.', removeCopy: '이 채팅이 일하던 {folder}의 워크트리는 남습니다. "워크트리" 화면에서 작업한 내용을 가져오거나 지울 수 있습니다.', removeDo: '지우기', removed: '"{title}" 채팅을 휴지통으로 옮겼습니다.', back: '방금 한 지우기 취소', unsaved: '저장하지 않고 닫을까요?', unsavedText: '여기에 쓰거나 바꾼 것이 아직 저장되지 않았습니다. 탭을 닫으면 사라집니다.', unsavedDo: '그래도 닫기', runs: '명령을 멈추고 닫을까요?', runsText: '이 터미널에서 명령이 아직 돌고 있습니다. 탭을 닫으면 멈춥니다.', runsNames: '함께 끝나는 프로그램: {names}. 거기서 저장하지 않은 것은 사라집니다.', runsDo: '멈추고 닫기' },
})

const { name, chat, tab, folder } = layout.dialog
const card = state.cards[chat]
const title = ref(card?.title ?? '')
const busy = ref(false)
const input = useTemplateRef('input')
onMounted(() => input.value?.select())
const done = () => (layout.dialog = null)

async function rename() {
  if (!title.value.trim()) return
  busy.value = true
  await attempt(() => ask('chat', 'rename', { chat, title: title.value }))
  done()
}

const family = computed(() => Object.values(state.cards).filter((other) => other.id !== chat && topOf(other, state.cards).id === chat))
async function remove() {
  busy.value = true
  await attempt(async () => {
    const gone = [...family.value, card].map(({ id }) => id)
    await keepWithout(card)
    for (const id of gone) await ask('chat', 'remove', { chat: id })
    notice(t('removed', { title: card.title }), 'done', { act: { label: t('back'), run: () => attempt(async () => {
      for (const id of gone.toReversed()) await ask('chat', 'unremove', { chat: id })
      open({ pane: 'chat', chat })
    }) } })
  })
  done()
}

/** What ends when the tab closes. */
const programs = ref([])
if (name === 'runs') programsOf(layout.tabs.find(({ id }) => id === tab)).then((names) => (programs.value = names))
const shut = () => (done(), close(tab, { sure: true }))
</script>

<template>
  <Dialog v-if="name === 'rename'" :title="t('rename')" @close="done">
    <Field v-slot="{ id }" :label="t('name')"><input :id="id" ref="input" v-model="title" class="input" type="text" maxlength="120" spellcheck="false" @keydown.enter="$event.isComposing || rename()" /></Field>
    <template #actions>
      <Button @click="done">{{ t('cancel') }}</Button>
      <Button kind="primary" :busy="busy" :disabled="!title.trim()" @click="rename">{{ t('save') }}</Button>
    </template>
  </Dialog>
  <Dialog v-else-if="name === 'remove'" :title="t('remove')" @close="done">
    <p class="text">{{ t('removeText', { title: card.title }) }}</p>
    <p v-if="works(card)">{{ t('removeWorks') }}</p>
    <p v-if="family.length">{{ t('removeMore', { n: family.length }) }}</p>
    <p v-if="card.copy_of && !card.gone">{{ t('removeCopy', { folder: nameOf(card.copy_of) }) }}</p>
    <template #actions>
      <Button @click="done">{{ t('cancel') }}</Button>
      <Button kind="danger" :busy="busy" @click="remove">{{ t('removeDo') }}</Button>
    </template>
  </Dialog>
  <ProjectEdit v-else-if="name === 'project'" :folder="folder" @close="done" />
  <ProjectDelete v-else-if="name === 'removeProject'" :folder="folder" @close="done" />
  <Dialog v-else :title="t(name)" @close="done">
    <p>{{ t(`${name}Text`) }}</p>
    <p v-if="programs.length" class="text">{{ t('runsNames', { names: programs.join(', ') }) }}</p>
    <template #actions>
      <Button @click="done">{{ t('cancel') }}</Button>
      <Button kind="danger" @click="shut">{{ t(`${name}Do`) }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.text {
  overflow-wrap: anywhere;
}
</style>
