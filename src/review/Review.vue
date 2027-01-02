<script setup>
// What a chat changed: the files, their lines, comments on them, keeping, taking back, checking and going back in time.
import { CheckCheck, ChevronDown, ChevronUp, Ellipsis, FileDiff, FileMinus, FilePen, FilePlus, FolderInput, MessageSquare, RotateCw, SearchCheck, Undo2, UserPen, X } from '../ui/icons.js'
import { computed, nextTick, onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import GoOn from '../chat/GoOn.vue'
import HandOver from '../chat/HandOver.vue'
import { ask, on } from '../engine.js'
import { open } from '../layout/layout.js'
import { within } from '../layout/same.js'
import { unsavedWhile } from '../layout/unsaved.js'
import { addPiece, draftOf, piece, toText } from '../pieces.js'
import InCopy from '../projects/InCopy.vue'
import { attempt, notice, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Menu from '../ui/Menu.vue'
import Pane from '../ui/Pane.vue'
import { words } from '../words.js'
import { whenBack } from './again.js'
import BringBack from './BringBack.vue'
import CheckBar from './CheckBar.vue'
import Diff from './Diff.vue'
import Pictures from './Pictures.vue'
import { placeOf, returning } from './places.js'
import Points from './Points.vue'

const props = defineProps({ at: { type: Object, required: true } })
const t = words({
  en: {
    title: 'Changes',
    count: '{n} files',
    one: '1 file',
    files: 'Changed files',
    loading: 'Comparing the files …',
    empty: 'Nothing to look at',
    emptyText: 'Files that this chat changes appear here until you keep them or put them back.',
    again: 'Try again',
    refresh: 'Look at the files again',
    back: 'Bring back',
    review: 'Ask for a review',
    reviewTask: 'Review the changes of this chat.',
    added: 'New file',
    removed: 'Deleted file',
    changed: 'Changed file',
    lines: '{a} lines added, {b} removed',
    previous: 'Previous change (P)',
    next: 'Next change (N)',
    undo: 'Undo',
    keep: 'Keep',
    undoAll: 'Undo all',
    keepAll: 'Keep all',
    keepHint: 'Accepts the changes and takes them off this list. The files stay as they are.',
    undoHint: 'Puts the files back to how they were before this chat changed them.',
    yours: 'Not only the chat changed this file. You, another chat or another program did too, or may have.',
    command: 'A command changed this file. Only the time shows that, so if you saved the file at the same moment, your lines are among these.',
    large: 'This file is too large to show here. You can still keep or undo it.',
    binary: 'This is not a text file, so there are no lines to show. You can still keep or undo it.',
    unkept: 'No copy of this file was kept, because it is too large or there are too many such files. It cannot be put back here.',
    long: 'There are too many changed lines to show. You can still keep or undo the file.',
    ends: 'The ends of the lines (CRLF or LF) or invisible marks changed as well.',
    onlyEnds: 'Only the ends of the lines (CRLF or LF) or invisible marks changed.',
    mode: 'Only the rights of the file changed.',
    blank: 'The file is empty.',
    busy: 'The chat is still at work. Stop it before you put files back.',
    stop: 'Stop',
    undone: 'The files are back as they were.',
    taken: 'The changes are in the files again.',
    without: 'No copy was kept of these, so they stay as they are: {files}',
    redo: 'Take that back',
    kept: 'Accepted, and off this list: {files}. The files stay as they are.',
    unkeep: 'Take that back',
    more: 'More',
    close: 'Close',
    question: 'Overwrite changes that may be yours?',
    questionText: 'Not only the chat changed these files. You, another chat or another program did too, or may have. All of that goes out of the files:',
    copied: 'A copy is kept, so you can take it back afterwards.',
    returning: 'Putting files back …',
    returningOf: 'Putting files back, {done} of {of}',
    rest: 'Novifex ended while it put files back. {n} files are not back yet.',
    restOne: 'Novifex ended while it put files back. 1 file is not back yet.',
    finish: 'Put them back',
    aside: 'Not looked into: {names}. What a command changed there is not listed and cannot be put back.',
    leave: 'Leave these as they are',
    overwrite: 'Overwrite',
    cancel: 'Cancel',
    comments: '{n} comments for the chat',
    comment: '1 comment for the chat',
    toChat: 'Show in the chat',
    sent: 'The comments are in the chat now.',
    send: 'Send',
  },
  ko: {
    title: '바뀐 파일',
    count: '파일 {n}개',
    one: '파일 1개',
    files: '바뀐 파일',
    loading: '파일을 비교하고 있습니다 …',
    empty: '볼 것이 없습니다',
    emptyText: '이 채팅이 바꾼 파일이 여기에 나옵니다. 그대로 두거나 되돌리면 목록에서 빠집니다.',
    again: '다시 시도',
    refresh: '파일 다시 보기',
    back: '가져오기',
    review: '검토 맡기기',
    reviewTask: '이 채팅이 바꾼 내용을 검토해 주세요.',
    added: '새 파일',
    removed: '지운 파일',
    changed: '고친 파일',
    lines: '{a}줄 추가, {b}줄 삭제',
    previous: '이전 바뀐 곳 (P)',
    next: '다음 바뀐 곳 (N)',
    undo: '되돌리기',
    keep: '그대로 두기',
    undoAll: '모두 되돌리기',
    keepAll: '모두 그대로 두기',
    keepHint: '바뀐 내용을 받아들이고 목록에서 뺍니다. 파일은 그대로입니다.',
    undoHint: '이 채팅이 바꾸기 전 상태로 파일을 되돌립니다.',
    yours: '이 채팅만 바꾼 파일이 아닙니다. 직접 바꿨거나 다른 채팅, 다른 프로그램이 바꾼 내용이 있을 수 있습니다.',
    command: '명령이 바꾼 파일입니다. 바뀐 시각으로만 알 수 있어서, 같은 순간에 직접 저장했다면 그 내용도 여기에 섞여 있습니다.',
    large: '파일이 너무 커서 여기에 보이지 않습니다. 그대로 두거나 되돌릴 수는 있습니다.',
    binary: '텍스트 파일이 아니라 보여 줄 줄이 없습니다. 그대로 두거나 되돌릴 수는 있습니다.',
    unkept: '너무 크거나 이런 파일이 너무 많아서 사본을 남기지 못했습니다. 여기서 되돌릴 수 없습니다.',
    long: '바뀐 줄이 너무 많아 여기에 보이지 않습니다. 그대로 두거나 되돌릴 수는 있습니다.',
    ends: '줄 끝(CRLF, LF)이나 보이지 않는 표시도 바뀌었습니다.',
    onlyEnds: '줄 끝(CRLF, LF)이나 보이지 않는 표시만 바뀌었습니다.',
    mode: '파일의 권한만 바뀌었습니다.',
    blank: '빈 파일입니다.',
    busy: '채팅이 아직 일하고 있습니다. 파일을 되돌리려면 먼저 멈추세요.',
    stop: '멈추기',
    undone: '파일을 되돌렸습니다.',
    taken: '바뀐 내용을 파일에 다시 넣었습니다.',
    without: '사본이 없어 그대로 둔 파일: {files}',
    redo: '방금 한 되돌리기 취소',
    kept: '받아들이고 목록에서 뺐습니다: {files}. 파일은 그대로입니다.',
    unkeep: '방금 한 그대로 두기 취소',
    more: '더 보기',
    close: '닫기',
    question: '직접 바꾼 내용일 수 있습니다. 덮어쓸까요?',
    questionText: '이 채팅만 바꾼 파일이 아닙니다. 직접 바꿨거나 다른 채팅, 다른 프로그램이 바꾼 내용이 있을 수 있고, 그것까지 모두 파일에서 빠집니다:',
    copied: '사본을 남기므로 나중에 취소할 수 있습니다.',
    returning: '파일을 되돌리는 중 …',
    returningOf: '파일을 되돌리는 중: {of}개 중 {done}개',
    rest: '파일을 되돌리는 도중에 Novifex가 꺼졌습니다. 아직 되돌리지 못한 파일이 {n}개 있습니다.',
    restOne: '파일을 되돌리는 도중에 Novifex가 꺼졌습니다. 아직 되돌리지 못한 파일이 1개 있습니다.',
    finish: '마저 되돌리기',
    aside: '안을 살펴보지 않은 폴더: {names}. 명령이 여기서 바꾼 것은 목록에 없고 되돌릴 수 없습니다.',
    leave: '이 파일은 그대로 두기',
    overwrite: '덮어쓰기',
    cancel: '취소',
    comments: '채팅에 보낼 댓글 {n}개',
    comment: '채팅에 보낼 댓글 1개',
    toChat: '채팅에서 보기',
    sent: '댓글을 채팅에 보냈습니다.',
    send: '보내기',
  },
})
const ICONS = { added: FilePlus, removed: FileMinus, changed: FilePen }

const chat = props.at.chat
const card = computed(() => state.cards[chat])
const place = placeOf(chat)
unsavedWhile(() => Object.values(place.writing).some((comment) => comment?.note.trim()))
const changes = ref(null)
const points = ref([])
/** What the changes do not tell: { rest, aside }. */
const besides = ref({ rest: 0, aside: [] })
const problem = ref('')
const diff = useTemplateRef('diff')
const file = useTemplateRef('file')

const shown = computed(() => changes.value?.find((change) => change.path === place.path))
const sum = (key) => changes.value.reduce((all, change) => all + change[key], 0)
/** Without anything in it, there is no list beside the page. */
const hasList = computed(() => changes.value.length + points.value.length + besides.value.aside.length > 0)
/** The room for the list is kept while the files are compared, so nothing beside it moves then. */
const listed = computed(() => (changes.value ? hasList.value : !problem.value))
const parts = (path) => [path.slice(path.lastIndexOf('/') + 1), path.slice(0, path.lastIndexOf('/') + 1)]
const isLost = (change) => change?.note === 'unkept'
const isPicture = computed(() => ['large', 'binary'].includes(shown.value?.note) && /\.(png|jpe?g|gif|webp|avif|bmp|ico)$/i.test(shown.value.path))
/** How often the files were compared. */
const looks = ref(0)
const message = computed(() => {
  const { note, kind, hunks } = shown.value
  if (hunks.length || isPicture.value) return ''
  return t(note === 'ends' ? 'onlyEnds' : (note ?? (kind === 'changed' ? 'onlyEnds' : 'blank')))
})

function select(path) {
  if (path !== place.path) Object.assign(place, { path, scroll: 0 })
  // The layout keeps this object, so the tab shows the same file in another window or after a restart.
  props.at.path = path
}
/** The person looks at another file. It may have been changed outside of the app. */
function choose(path) {
  select(path)
  load()
}

let running = false
let again = false
/** Reads the changes anew. More calls while it runs make it run once more. */
async function load() {
  if (card.value?.gone) return
  again = running
  if (running) return
  running = true
  try {
    const [found, all] = [await ask('work', 'changes', { chat }), await ask('work', 'points', { chat })]
    const before = changes.value ?? []
    // What did not change stays the same object, so nothing is drawn again for it.
    changes.value = found.map((change) => {
      const old = before.find(({ path }) => path === change.path)
      return JSON.stringify(old) === JSON.stringify(change) ? old : change
    })
    points.value = all
    besides.value = await ask('work', 'besides', { chat })
    looks.value++
    problem.value = ''
    // The next file takes the place of one that is gone.
    if (!shown.value) select((found.find(({ path }) => path > place.path) ?? found.at(-1))?.path ?? place.path)
  } catch (error) {
    problem.value = error.message
  }
  running = false
  if (again) await load()
}
whenBack(load)
watch(() => card.value?.gone, load)
onMounted(async () => {
  await load()
  // The keys work at once, but nobody is interrupted while writing.
  if (['BODY', 'BUTTON'].includes(document.activeElement?.tagName)) diff.value?.focus()
})
onUnmounted(on('changed', (event) => {
  if (event.chat !== chat) return
  place.check.old = true
  // Taking that back now would also take back what was done since.
  undone.value = null
  load()
}))
// `open` of layout.js was called for this tab, for example by the button beside a step.
watch(() => props.at, ({ path }, old) => {
  if (path) select(within(card.value?.folder ?? '', path))
  if (old) load()
}, { immediate: true })

/** N and P walk through every change of every file. The place of the key counts, because a Korean keyboard writes other letters. */
async function key(event) {
  const step = { KeyN: 1, KeyP: -1 }[event.code]
  if (!step || event.ctrlKey || event.altKey || event.metaKey || event.target.closest('input, textarea, select, dialog')) return
  event.preventDefault()
  await go(step)
}
async function go(step) {
  if (diff.value?.go(step)) return
  const next = changes.value[changes.value.indexOf(shown.value) + step]
  if (!next) return
  choose(next.path)
  await nextTick()
  // A file without lines to show is a step of its own. The keys must still arrive then.
  if (diff.value) diff.value.go(step)
  else file.value.focus({ preventScroll: true })
}

/** Files are being put back. Nothing else can be done with them meanwhile. */
const busy = computed(() => ordered.value || !!returning[chat])
const ordered = ref(false)
// The old count is wrong then. The right one comes with the next list, which can take a while.
watch(() => !!returning[chat], (now) => now && (besides.value.rest = 0))
const REST = ['idle', 'stopped', 'failed']
const working = computed(() => card.value && !REST.includes(card.value.state))
const blocked = ref(false)
watch(working, (yes) => !yes && (blocked.value = false))
const stop = () => attempt(() => ask('chat', 'stop', { chat }))

/** Files that the person changed after the chat: {paths, all, again(yours)}. */
const question = ref(null)
/** What can be taken back: the files that were `kept`, or the checkpoint from before files were put back, and whether that
 * was to take such a step back. */
const undone = ref(null)
/** The files that had to stay as they were then. */
const without = ref('')
/** The work of the copy is coming back. */
const bringing = ref(false)

const keep = (paths) => attempt(async () => {
  await ask('work', 'keep', { chat, paths })
  undone.value = { kept: `${paths.slice(0, 3).join(', ')}${paths.length > 3 ? ` +${paths.length - 3}` : ''}` }
})
const unkeep = () => attempt(async () => {
  await ask('work', 'unkeep', { chat })
  undone.value = null
})
const all = computed(() => [
  { label: t('review'), icon: SearchCheck, run: () => (handing.value = true) },
  ...(card.value?.copy_of ? [{ label: t('back'), icon: FolderInput, run: () => (bringing.value = true) }] : []),
  null,
  { label: t('undoAll'), icon: Undo2, disabled: busy.value || changes.value.every(isLost), run: () => undo(changes.value) },
  { label: t('keepAll'), icon: CheckCheck, disabled: busy.value, run: () => keep(changes.value.map(({ path }) => path)) },
])
function undo(some) {
  const paths = some.filter((change) => !isLost(change)).map(({ path }) => path)
  return putBack('revert', { paths }, paths.length, some.filter(isLost).map(({ path }) => path).join(', '))
}
const finish = () => putBack('finish', {}, Infinity, '')
const restore = (point) => putBack('restore', { point: point.id }, Infinity, '')

/** `taken`: it takes back the step that was just taken back. */
function putBack(order, values, all, lost, yours = 'ask', taken = values.point !== undefined && values.point === undone.value?.id && !undone.value.taken) {
  question.value = undone.value = null
  if (working.value) return void (blocked.value = true)
  return attempt(async () => {
    ordered.value = true
    const held = await ask('work', order, { chat, ...values, yours }).finally(() => (ordered.value = false))
    if (held) return void (question.value = { paths: held, all: held.length === all, again: (how) => putBack(order, values, all, lost, how, taken) })
    besides.value.rest = 0
    const last = points.value.at(-1)
    points.value = await ask('work', 'points', { chat })
    const made = points.value.at(-1)
    // Nothing was put back if there is no new checkpoint.
    undone.value = made?.id !== last?.id && { ...made, taken }
    without.value = lost
  })
}

const comments = computed(() => draftOf(chat).pieces.filter((item) => item.spot))
function add({ id, path, note, text, spot, first, last }) {
  const old = comments.value.find((item) => item.id === id)
  if (old) return void (old.note = note)
  const title = `${parts(path)[0]} ${last > first ? `${first}–${last}` : first}`
  addPiece(chat, { ...piece({ kind: 'diff', title, from: `${path}:${first}`, text, note }), path, spot, first, last })
}
const drop = (id) => (draftOf(chat).pieces = draftOf(chat).pieces.filter((item) => item.id !== id))
const send = () => attempt(async () => {
  const sent = comments.value
  await ask('chat', 'send', { chat, text: toText({ pieces: sent, text: '' }) })
  draftOf(chat).pieces = draftOf(chat).pieces.filter((item) => !sent.includes(item))
  notice(t('sent'), 'done', { act: { label: t('toChat'), run: () => open({ pane: 'chat', chat }) } })
})

const handing = ref(false)
function handed(helper) {
  handing.value = false
  open({ pane: 'chat', chat: helper }, { where: 'side' })
}
</script>

<template>
  <Pane :class="{ copy: card?.copy_of }" :title="t('title')" fixed :aria-busy="!changes && !problem" @keydown="key">
    <template #title>
      <template v-if="card"><MessageSquare :size="16" aria-hidden="true" /><span class="main clip" :title="card.title">{{ card.title }}</span></template>
      <span v-if="changes?.length && !card?.gone" class="count caption muted">
        {{ changes.length === 1 ? t('one') : t('count', { n: changes.length }) }}
        <span class="numbers sums"><span class="plus">+{{ sum('added') }}</span> <span class="minus">−{{ sum('removed') }}</span></span>
      </span>
      <InCopy v-if="card" :folder="card.folder" />
    </template>
    <template v-if="!card?.gone" #buttons>
      <Button kind="quiet" :icon="RotateCw" :label="t('refresh')" @click="load" />
      <!-- In a narrow pane there is no room for the words, and icons alone do not say enough about this. -->
      <span v-if="changes?.length" class="narrow"><Menu :label="t('more')" :icon="Ellipsis" :items="all" /></span>
      <template v-if="changes?.length">
        <Button class="wide" kind="quiet" @click="handing = true">{{ t('review') }}</Button>
        <Button v-if="card?.copy_of" class="wide" :icon="FolderInput" @click="bringing = true">{{ t('back') }}</Button>
        <Button class="wide" :title="t('undoHint')" :disabled="busy || changes.every(isLost)" @click="undo(changes)">{{ t('undoAll') }}</Button>
        <Button class="wide" :title="t('keepHint')" :disabled="busy" @click="keep(changes.map(({ path }) => path))">{{ t('keepAll') }}</Button>
      </template>
      <!-- It is the only one then, so there is always room for it. -->
      <Button v-else-if="card?.copy_of" :icon="FolderInput" @click="bringing = true">{{ t('back') }}</Button>
    </template>

    <GoOn v-if="card?.gone" class="gone" :card="card" />
    <div v-else class="review" :class="{ listed }">
      <div class="messages">
        <Banner v-if="problem" tone="danger" :text="problem"><Button size="small" @click="load">{{ t('again') }}</Button></Banner>
        <Banner v-if="blocked" tone="warning" :text="t('busy')"><Button size="small" @click="stop">{{ t('stop') }}</Button></Banner>
        <Banner v-if="busy" class="numbers" tone="hint" :text="returning[chat] ? t('returningOf', returning[chat]) : t('returning')" />
        <Banner v-else-if="besides.rest" tone="warning" :text="besides.rest === 1 ? t('restOne') : t('rest', { n: besides.rest })"><Button size="small" @click="finish">{{ t('finish') }}</Button></Banner>
        <Banner v-if="undone?.kept" tone="success" :text="t('kept', { files: undone.kept })">
          <Button size="small" @click="unkeep">{{ t('unkeep') }}</Button>
          <Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="undone = null" />
        </Banner>
        <Banner v-else-if="undone" tone="success" :text="[t(undone.taken ? 'taken' : 'undone'), without && t('without', { files: without })].join(' ')">
          <Button size="small" @click="restore(undone)">{{ t('redo') }}</Button>
          <Button size="small" kind="quiet" :icon="X" :label="t('close')" @click="undone = null" />
        </Banner>
      </div>

      <p v-if="!changes && !problem" class="wait muted" role="status">{{ t('loading') }}</p>
      <div v-else-if="changes" class="columns" :class="{ alone: !hasList }">
        <div v-if="hasList" class="side">
          <p v-if="besides.aside.length" class="aside muted caption" :title="besides.aside.join('\n')">{{ t('aside', { names: besides.aside.slice(0, 4).join(', ') + (besides.aside.length > 4 ? ` +${besides.aside.length - 4}` : '') }) }}</p>
          <nav v-if="changes.length" :aria-label="t('files')">
            <button v-for="change in changes" :key="change.path" type="button" class="row file" :aria-current="change.path === place.path" :title="change.path" @click="choose(change.path)">
              <component :is="ICONS[change.kind]" :size="16" :aria-label="t(change.kind)" />
              <span class="clip">{{ parts(change.path)[0] }} <span class="muted caption">{{ parts(change.path)[1] }}</span></span>
              <UserPen v-if="change.yours" class="warn" :size="16" :aria-label="t('yours')" />
              <span class="numbers caption counts" :title="t('lines', { a: change.added, b: change.removed })"><span v-if="change.added" class="plus">+{{ change.added }}</span> <span v-if="change.removed" class="minus">−{{ change.removed }}</span></span>
            </button>
          </nav>
          <Points :points="points" :disabled="busy" @restore="restore" />
        </div>

        <Empty v-if="!changes.length" :icon="FileDiff" :title="t('empty')" :text="t('emptyText')" />
        <section v-else-if="shown" ref="file" class="shown paper" :data-keyboard="message || isPicture ? '' : null" tabindex="-1" :aria-label="shown.path">
          <header>
            <h3 class="path"><bdi>{{ shown.path }}</bdi></h3>
            <Button kind="quiet" :icon="ChevronUp" :label="t('previous')" @click="go(-1)" />
            <Button kind="quiet" :icon="ChevronDown" :label="t('next')" @click="go(1)" />
            <Button v-if="!isLost(shown)" :title="t('undoHint')" :disabled="busy" @click="undo([shown])">{{ t('undo') }}</Button>
            <Button kind="primary" :title="t('keepHint')" :disabled="busy" @click="keep([shown.path])">{{ t('keep') }}</Button>
          </header>
          <p v-if="shown.yours" class="about caption"><UserPen class="warn" :size="16" aria-hidden="true" />{{ t('yours') }}</p>
          <p v-else-if="shown.command" class="about caption muted">{{ t('command') }}</p>
          <p v-if="shown.hunks.length && shown.note === 'ends'" class="about caption muted">{{ t('ends') }}</p>
          <p v-if="message" class="wait muted">{{ message }}</p>
          <Pictures v-else-if="isPicture" class="pictures" :chat="chat" :path="shown.path" :look="looks" />
          <Diff v-else ref="diff" class="fills" data-keyboard v-model:writing="place.writing[shown.path]" v-model:scroll="place.scroll" :change="shown" :comments="comments.filter(({ path }) => path === shown.path)" @add="add" @drop="drop" />
        </section>
      </div>

      <div v-if="comments.length" class="collected" role="status">
        <span class="clip">{{ comments.length === 1 ? t('comment') : t('comments', { n: comments.length }) }}</span>
        <Button size="small" kind="quiet" @click="open({ pane: 'chat', chat })">{{ t('toChat') }}</Button>
        <Button size="small" @click="send">{{ t('send') }}</Button>
      </div>
      <CheckBar v-if="card" v-model:run="place.check" :chat="chat" :folder="card.folder" />
    </div>

    <Dialog v-if="question" :title="t('question')" @close="question = null">
      <p>{{ t('questionText') }}</p>
      <ul><li v-for="path in question.paths.slice(0, 12)" :key="path"><code>{{ path }}</code></li><li v-if="question.paths.length > 12">… +{{ question.paths.length - 12 }}</li></ul>
      <p>{{ t('copied') }}</p>
      <template #actions>
        <Button @click="question = null">{{ t('cancel') }}</Button>
        <Button v-if="!question.all" @click="question.again('leave')">{{ t('leave') }}</Button>
        <Button kind="danger" @click="question.again('overwrite')">{{ t('overwrite') }}</Button>
      </template>
    </Dialog>
    <BringBack v-if="bringing" :path="card.folder" :chat="chat" @close="bringing = false" />
    <HandOver v-if="handing" :chat="chat" role="review" :text="t('reviewTask')" @close="handing = false" @started="handed" />
  </Pane>
</template>

<style scoped>
.pane {
  container-type: inline-size;
}

/* In a copy there is one more button. */
@container (min-width: 721px) {
  .pane:not(.copy) .narrow {
    display: none;
  }
}

@container (min-width: 861px) {
  .narrow {
    display: none;
  }
}

@container (max-width: 720px) {
  .wide {
    display: none;
  }
}

@container (max-width: 860px) {
  .copy .wide {
    display: none;
  }
}

/* One letter of it would say nothing. So the title is cut instead. */
.count {
  flex: none;
}

.sums {
  margin-inline-start: var(--space-4);
}

/* That it is a copy says more than the numbers. Each file shows its own. */
@container (max-width: 480px) {
  .copy .count {
    display: none;
  }
}

@container (max-width: 360px) {
  .sums {
    display: none;
  }
}

.review {
  /* What stands under the page starts where the page does. */
  --start: var(--space-16);
  /* Its height is that of the pane, never that of the lines in it. */
  container-type: size;
  display: grid;
  /* If there is no place for everything, all of it scrolls together. */
  grid-template-rows: auto minmax(240px, 1fr) auto auto;
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  overflow-y: auto;
}

.listed {
  --start: 240px;
}

.gone {
  margin: var(--space-16);
}

/* Each part has its place, also while others are missing. */
.columns,
.wait {
  grid-row: 2;
}

.collected {
  grid-row: 3;
}

.review > :deep(.check) {
  grid-row: 4;
  margin-inline: var(--start) var(--space-16);
}

.messages:not(:empty) {
  display: grid;
  gap: var(--space-8);
  padding-block-end: var(--space-8);
}

.messages > * {
  margin: var(--space-8) var(--space-16) 0;
}

.columns {
  display: grid;
  grid-template-columns: 240px minmax(0, 1fr);
  min-height: 0;
}

.columns.alone {
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
}

.side {
  padding: var(--space-8);
  overflow: auto;
}

.aside {
  padding: var(--space-8);
  overflow-wrap: anywhere;
}

.file .clip {
  flex: 1;
}

.file svg {
  flex: none;
}

/* The name of the file and its lines. */
.shown {
  display: grid;
  grid-template-rows: auto auto auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  margin-inline-end: var(--space-16);
}

.shown > :deep(.diff),
.shown > .pictures,
.shown > .wait {
  grid-row: 4;
}

.shown > header {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 48px;
  padding: 0 var(--space-16);
  background: var(--color-surface);
}

@media (forced-colors: active) {
  .shown > header {
    border-block-end: var(--border-thin) solid;
  }
}

/* The end of a path says more than its start. */
.path {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  direction: rtl;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.about {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-8) var(--space-16) 0;
}

.wait {
  padding: var(--space-24) var(--space-16);
  text-align: center;
}

.counts {
  font-weight: var(--weight-regular);
}

.plus {
  color: var(--color-success);
}

.minus {
  color: var(--color-danger);
}

.warn {
  flex: none;
  color: var(--color-warning-mark);
}

.collected {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-large);
  margin-inline: var(--start) var(--space-16);
  padding-inline-start: var(--space-16);
}

.collected .clip {
  flex: 1;
}

ul {
  max-height: 240px;
  padding-inline-start: var(--space-20);
  overflow: auto;
  overflow-wrap: anywhere;
}

@container (max-width: 640px) {
  .columns {
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
  }

  .side {
    max-height: min(160px, 25cqh);
  }

  .listed {
    --start: var(--space-16);
  }

  .shown {
    margin-inline-start: var(--space-16);
  }

  .side:has(details[open]) {
    max-height: 60cqh;
  }
}
</style>
