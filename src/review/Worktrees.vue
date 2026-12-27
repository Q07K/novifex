<script setup>
// The copies of a repository that chats work in. Their work comes back from here, and here they are removed.
import { FolderInput, FolderOpen, GitBranch, MessageSquare, RotateCw, Trash2 } from '../ui/icons.js'
import { onUnmounted, ref, watch } from 'vue'
import { isWorking } from '../chat/status.js'
import { ask, on } from '../engine.js'
import { openOutside } from '../host.js'
import { open } from '../layout/layout.js'
import Place from '../projects/Place.vue'
import { attempt, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Pane from '../ui/Pane.vue'
import { words } from '../words.js'
import { whenBack } from './again.js'
import BringBack from './BringBack.vue'

/** `at.folder` is the original folder, not a copy. */
const props = defineProps({ at: { type: Object, required: true } })
const t = words({
  en: {
    title: 'Copies',
    loading: 'Looking for copies …',
    again: 'Look again',
    none: 'No copies',
    noneText: 'A copy is a second folder with the project, on a branch of its own (a Git worktree). A chat that works in one leaves your files alone. Choose it when you start a chat.',
    noRepository: 'This folder has no git repository',
    noRepositoryText: 'Copies need one. Checkpoints work without it, so you can still take back what a chat changed.',
    changed: 'Not committed yet',
    clean: 'All committed',
    unnamed: 'The chat is gone',
    chat: 'Open the chat',
    folder: 'Open the folder',
    remove: 'Remove',
    back: 'Bring back',
    question: 'Remove this copy?',
    ends: 'The chat “{title}” ends here. Afterwards it can go on in the original folder or in a new copy.',
    cleanText: 'The folder is deleted. Commits that are not on another branch stay on {branch}.',
    dirtyText: 'It has work that is not committed. It is deleted with the folder and cannot be brought back:',
    ignoredText: 'Git ignores these files, so they are in no commit. They are deleted too:',
    more: 'and {n} more',
    cancel: 'Cancel',
    force: 'Delete these files too',
  },
  ko: {
    title: '워크트리',
    loading: '워크트리를 찾고 있습니다 …',
    again: '다시 찾기',
    none: '워크트리가 없습니다',
    noneText: '워크트리는 프로젝트를 다른 브랜치로 하나 더 펼친 폴더입니다. 여기서 일하는 채팅은 원래 파일을 건드리지 않습니다. 채팅을 시작할 때 고를 수 있습니다.',
    noRepository: 'git 저장소가 아닌 폴더입니다',
    noRepositoryText: '워크트리는 git 저장소에서만 쓸 수 있습니다. 체크포인트는 저장소가 없어도 되니, 채팅이 바꾼 내용은 되돌릴 수 있습니다.',
    changed: '커밋하지 않은 내용 있음',
    clean: '모두 커밋함',
    unnamed: '채팅이 없음',
    chat: '채팅 열기',
    folder: '폴더 열기',
    remove: '지우기',
    back: '가져오기',
    question: '이 워크트리를 지울까요?',
    ends: '채팅 “{title}”은(는) 여기서 끝납니다. 나중에 원래 폴더나 새 워크트리에서 이어 갈 수 있습니다.',
    cleanText: '폴더를 지웁니다. 다른 브랜치에 없는 커밋은 {branch}에 남습니다.',
    dirtyText: '커밋하지 않은 내용이 있습니다. 폴더와 함께 지워지고 되살릴 수 없습니다:',
    ignoredText: 'Git이 무시하는 파일이라 커밋에 없습니다. 함께 지워집니다:',
    more: '외 {n}개',
    cancel: '취소',
    force: '이 파일들까지 지우기',
  },
})

const list = ref(null)
const problem = ref('')
const noRepository = ref(false)
const picked = ref(null)
const removing = ref(false)
/** The copy whose work comes back. */
const bringing = ref(null)

let turn = 0
async function load() {
  const mine = ++turn
  try {
    const found = await ask('work', 'worktrees', { folder: props.at.folder })
    // An answer to an earlier question can come later.
    if (mine !== turn) return
    list.value = found
    problem.value = ''
    noRepository.value = false
  } catch (error) {
    if (mine !== turn) return
    problem.value = error.message
    noRepository.value = Boolean(error.said?.includes('not in a git repository'))
  }
}
load()
// A new chat may have a new copy. A commit changes no file, so nothing tells of it, but the chat has come to rest then.
watch(() => Object.values(state.cards).filter((card) => card.copy_of).map((card) => card.id + card.gone + isWorking(card)).join(), load)
onUnmounted(on('changed', (event) => list.value?.some((tree) => tree.chat === event.chat) && load()))
whenBack(load)

const name = (tree) => state.cards[tree.chat]?.title
const SOME = 8
/** Whether files would be lost with the copy. */
const loses = (tree) => tree.changed || tree.ignored.length > 0

/** What is lost has to be known now, not since the page was opened. */
async function pick({ path }) {
  await load()
  picked.value = list.value.find((tree) => tree.path === path) ?? null
}

async function remove(force) {
  removing.value = true
  await attempt(() => ask('work', 'remove_worktree', { path: picked.value.path, force }))
  removing.value = false
  picked.value = null
  await load()
}
</script>

<template>
  <Pane :title="t('title')">
    <template #title><Place :folder="at.folder" /></template>
    <template #buttons>
      <Button v-if="!noRepository" kind="quiet" :icon="RotateCw" :label="t('again')" @click="load" />
    </template>

    <Empty v-if="noRepository" :icon="GitBranch" :title="t('noRepository')" :text="t('noRepositoryText')" />
    <div v-else class="page">
      <Banner v-if="problem" tone="danger" :text="problem"><Button size="small" @click="load">{{ t('again') }}</Button></Banner>
      <p v-if="!list && !problem" class="muted" role="status">{{ t('loading') }}</p>
      <Empty v-else-if="list && !list.length" :icon="GitBranch" :title="t('none')" :text="t('noneText')" />
      <ul v-else-if="list">
        <li v-for="tree in list" :key="tree.path">
          <div class="head">
            <GitBranch :size="16" aria-hidden="true" />
            <div class="names">
              <h3 class="clip">{{ name(tree) ?? t('unnamed') }}</h3>
              <code class="muted clip" :title="tree.path">{{ tree.branch }}</code>
            </div>
            <Badge :tone="tree.changed ? 'warning' : 'plain'">{{ t(tree.changed ? 'changed' : 'clean') }}</Badge>
          </div>
          <div class="buttons">
            <Button :icon="FolderInput" @click="bringing = tree">{{ t('back') }}</Button>
            <Button v-if="name(tree)" :icon="MessageSquare" @click="open({ pane: 'chat', chat: tree.chat })">{{ t('chat') }}</Button>
            <Button :icon="FolderOpen" @click="attempt(() => openOutside(tree.path))">{{ t('folder') }}</Button>
            <Button kind="quiet" :icon="Trash2" @click="pick(tree)">{{ t('remove') }}</Button>
          </div>
        </li>
      </ul>
    </div>

    <Dialog v-if="picked" :title="t('question')" @close="picked = null">
      <p v-if="name(picked)">{{ t('ends', { title: name(picked) }) }}</p>
      <p>{{ t('cleanText', { branch: picked.branch }) }}</p>
      <p class="long caption muted">{{ picked.path }}</p>
      <template v-for="[text, paths] in [['dirtyText', picked.changed && (picked.open ?? [])], ['ignoredText', picked.ignored.length && picked.ignored]]" :key="text">
        <p v-if="paths">{{ t(text) }}</p>
        <ul v-if="paths?.length" class="long">
          <li v-for="path in paths.slice(0, SOME)" :key="path"><code>{{ path }}</code></li>
          <li v-if="paths.length > SOME" class="muted">{{ t('more', { n: paths.length - SOME }) }}</li>
        </ul>
      </template>
      <template #actions>
        <Button @click="picked = null">{{ t('cancel') }}</Button>
        <Button :kind="loses(picked) ? 'danger' : 'primary'" :busy="removing" @click="remove(loses(picked))">{{ t(loses(picked) ? 'force' : 'remove') }}</Button>
      </template>
    </Dialog>
    <BringBack v-if="bringing" :path="bringing.path" :chat="bringing.chat" @close="bringing = null, load()" />
  </Pane>
</template>

<style scoped>
.page {
  display: grid;
  gap: var(--space-16);
  max-width: calc(var(--layout-reading) + 2 * var(--space-24));
  margin-inline: auto;
  padding: var(--space-24);
}

.page > ul {
  display: grid;
  gap: var(--space-12);
  margin: 0;
  padding: 0;
  list-style: none;
}

.page li {
  display: grid;
  gap: var(--space-12);
  min-width: 0;
  padding-block: var(--space-16);
  border-top: var(--border-thin) solid var(--color-border);
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-12);
  min-width: 0;
}

.head svg {
  flex: none;
}

.names {
  display: grid;
  flex: 1;
  min-width: 0;
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}

.long {
  overflow-wrap: anywhere;
}

ul.long {
  padding-inline-start: var(--space-20);
}
</style>
