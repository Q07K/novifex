<script setup>
// The question before a project goes. It says what goes with it and what stays, and afterwards there is a way back.
import { computed, onUnmounted, ref } from 'vue'
import { ask } from '../engine.js'
import { attempt, notice, state } from '../store.js'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { words } from '../words.js'
import { chatsIn, linesOf, takeAway } from './dialogs.js'
import { closeEverywhere, countHere, countThere } from './leaving.js'
import { projectAt, putLook } from './projects.js'

const props = defineProps({ folder: { type: String, required: true } })
const emit = defineEmits(['close'])

const t = words({
  en: {
    title: 'Delete the project {name}?',
    chats: 'Its chats leave the list and go to the bin folder of the app: {n}.',
    family: 'Their helpers and side questions go with them: {n}.',
    tabsToo: 'Its open tabs close, too.',
    tabs: 'Its open tabs close.',
    losing: 'In some of them something is not saved yet, and it is lost: {n}.',
    staying: 'Tabs stay open if something in them is not saved or still running: {n}.',
    busy: '“{title}” is still working. It stops.',
    allBusy: 'Some chats are still working, and all of them stop: {n}.',
    copies: 'The copies that its chats worked in stay: {n}. You find them in “Copies”, and there their work can be brought back or removed.',
    folder: 'The folder {folder} and its files stay as they are.',
    cancel: 'Cancel',
    remove: 'Delete the project',
    removed: 'The project {name} was deleted',
    some: 'Chats of {name} that were deleted: {n}',
    refused: '“{title}” could not be deleted. {why}',
    back: 'Undo',
  },
  ko: {
    title: '{name} 프로젝트를 삭제할까요?',
    chats: '채팅 {n}개가 목록에서 빠지고 앱의 휴지통 폴더로 갑니다.',
    family: '도우미와 곁에서 물은 것 {n}개도 함께 갑니다.',
    tabsToo: '열려 있는 탭도 함께 닫힙니다.',
    tabs: '열려 있는 탭이 닫힙니다.',
    losing: '그중 {n}개에는 저장하지 않은 것이 있습니다. 닫히면 사라집니다.',
    staying: '저장하지 않은 것이 있거나 명령이 돌고 있는 탭 {n}개는 닫지 않습니다.',
    busy: '"{title}" 채팅이 아직 일하는 중입니다. 삭제하면 멈춥니다.',
    allBusy: '채팅 {n}개가 아직 일하는 중입니다. 삭제하면 모두 멈춥니다.',
    copies: '채팅이 일하던 워크트리 {n}개는 남습니다. "워크트리" 화면에서 작업한 내용을 가져오거나 지울 수 있습니다.',
    folder: '{folder} 폴더와 그 안의 파일은 그대로 남습니다.',
    cancel: '취소',
    remove: '프로젝트 삭제',
    removed: '{name} 프로젝트를 삭제했습니다',
    some: '{name} 프로젝트의 채팅 {n}개를 삭제했습니다',
    refused: '"{title}" 채팅은 삭제하지 못했습니다. {why}',
    back: '되돌리기',
  },
})

const { folder, name } = projectAt(props.folder)
const busy = ref(false)
const chats = computed(() => chatsIn(folder, state.cards))
/** What the other windows have of it. */
const others = ref([])
onUnmounted(countThere(folder, (counts) => others.value.push(counts)))
const tabs = computed(() => [countHere(folder), ...others.value].reduce((all, one) => Object.fromEntries(Object.entries(all).map(([key, n]) => [key, n + one[key]]))))
/** While the chats go, one after the other, the text stays as it was read. */
const lines = computed((before) => (busy.value ? before : linesOf({ folder, chats: chats.value, tabs: tabs.value })))

async function remove() {
  const all = chats.value
  busy.value = true
  const openAgain = closeEverywhere(folder)
  const { gone, stayed, n } = await takeAway(all, (chat) => ask('chat', 'remove', { chat }))
  for (const one of stayed) notice(t('refused', one))
  // As long as a chat is left, the project is in the list and looks as before.
  const look = stayed.length ? null : await attempt(async () => ({ before: await putLook(folder) }))
  if (!look) openAgain()
  const undo = async () => {
    if (look) await attempt(() => putLook(folder, look.before))
    // A chat comes before its helpers.
    for (const chat of gone.toReversed()) await attempt(() => ask('chat', 'unremove', { chat }))
    openAgain(gone)
  }
  if (look || n) notice(look ? t('removed', { name }) : t('some', { name, n }), 'undo', { act: { label: t('back'), run: undo } })
  emit('close')
}
</script>

<template>
  <Dialog :title="t('title', { name })" @close="busy || emit('close')">
    <p v-for="[key, values] in lines" :key="key">{{ t(key, values) }}</p>
    <template #actions>
      <Button :disabled="busy" @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="danger" :busy="busy" @click="remove">{{ t('remove') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
p {
  overflow-wrap: anywhere;
}
</style>
