<script setup>
// Every way to close the window comes here: its X, Alt+F4, its last tab. First everything is saved. Then the person is
// asked if work would stop or something could not be saved. At last the window waits for files that are still written.
import { computed, onUnmounted, ref } from 'vue'
import { ask, on } from '../engine.js'
import { beforeClose, closeHeard, closeNow } from '../host.js'
import { nameOf, programsOf } from '../panes.js'
import { places, returning } from '../review/places.js'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { words } from '../words.js'
import { works } from './chats.js'
import { layout } from './layout.js'

const t = words({
  en: {
    app: 'Close Novifex?',
    window: 'Close this window?',
    chats: 'These chats are still working. They stop where they are, and you can continue them later.',
    test: 'A model test is running. It stops, and the results so far are kept.',
    turn: '{model}, {turn} of {of}',
    check: 'This check is still running. It stops without a result.',
    more: 'and {n} more',
    runs: 'In these terminals something is still running. It stops when the window closes, and what is not saved in it is lost.',
    lost: 'This is not saved. It is lost when the window closes.',
    done: 'The work is finished. You can close it now.',
    cancel: 'Cancel',
    close: 'Close anyway',
    saving: 'Saving …',
    savingText: 'The window closes as soon as everything is saved.',
    now: 'Close without saving',
    shut: 'Close',
    files: 'Still writing files …',
    filesText: 'Files are being put back, brought back, copied or removed. The window closes as soon as that is done.',
    back: 'Putting files back, {done} of {of}. The window closes as soon as all are back.',
    backAnyway: 'If you close it now, Novifex goes on without a window until all are back.',
  },
  ko: {
    app: 'Novifex를 닫을까요?',
    window: '이 창을 닫을까요?',
    chats: '아래 채팅이 아직 일하고 있습니다. 닫으면 그 자리에서 멈추고, 나중에 이어서 할 수 있습니다.',
    test: '모델 시험을 하고 있습니다. 닫으면 멈추고, 지금까지 나온 결과는 남습니다.',
    turn: '{model}, {of}개 중 {turn}번째',
    check: '확인 명령을 아직 실행하고 있습니다. 닫으면 결과 없이 멈춥니다.',
    more: '그 밖에 {n}개',
    runs: '아래 터미널에서 명령이 아직 돌고 있습니다. 창을 닫으면 멈추고, 거기서 저장하지 않은 것은 사라집니다.',
    lost: '아래 내용은 저장되지 않았습니다. 창을 닫으면 사라집니다.',
    done: '하던 일이 끝났습니다. 이제 닫아도 됩니다.',
    cancel: '취소',
    close: '그래도 닫기',
    saving: '저장하는 중 …',
    savingText: '모두 저장하면 창이 닫힙니다.',
    now: '저장하지 않고 닫기',
    shut: '닫기',
    files: '아직 파일을 쓰는 중 …',
    filesText: '파일을 되돌리거나 가져오거나 복사하거나 지우고 있습니다. 끝나면 창이 닫힙니다.',
    back: '파일을 되돌리는 중입니다: {of}개 중 {done}개. 모두 되돌리면 창이 닫힙니다.',
    backAnyway: '지금 닫으면 모두 되돌릴 때까지 창 없이 계속합니다.',
  },
})
const MOST = 5
/** An engine that hangs must not hold the window. On a busy computer, one that works may take more than a second. */
const ANSWER = 3000
/** Saving is usually over before anyone could read about it. */
const QUICK = 500

/** The question: { last, lost, runs }. `last`: all work ends with this window. `lost`: names of what is not saved. `runs`: terminals at work. */
const asking = ref(null)
/** The model test at work, as far as this window has heard, or null. */
const test = ref(null)
const slow = ref(false)
/** An order that changes files of the person takes long. */
const writing = ref(false)
/** How many files are back, in all chats together. */
const back = computed(() => Object.values(returning).reduce((all, { done, of }) => ({ done: (all?.done ?? 0) + done, of: (all?.of ?? 0) + of }), null))
const working = computed(() => Object.values(state.cards).filter((card) => works(card) && card.kind !== 'test'))
/** Commands of the pages with changes. */
const checks = computed(() => Object.values(places).filter(({ check }) => check.since).map(({ check }) => check.command))
const groups = computed(() => [
  { text: t('chats'), names: asking.value.last ? working.value.map(({ title }) => title) : [] },
  { text: t('test'), names: asking.value.last && test.value ? [t('turn', test.value)] : [] },
  { text: t('check'), names: asking.value.last ? checks.value : [] },
  { text: t('runs'), names: asking.value.runs },
  { text: t('lost'), names: asking.value.lost },
].filter(({ names }) => names.length))

async function save() {
  const timer = setTimeout(() => (slow.value = true), QUICK)
  const answers = await Promise.all([...beforeClose].map((ready) => ready()))
  clearTimeout(timer)
  slow.value = false
  const open = layout.tabs.filter((tab) => tab.unsaved).map(({ at }) => nameOf(at).full)
  return [...answers.flat().filter((name) => name !== true), ...open]
}
/** Only a page that was loaded in the middle of a test has not heard of it. The others need no answer of a busy engine. */
async function findTest() {
  if (test.value) return
  const now = await Promise.race([ask('evaluate', 'now').catch(() => null), new Promise((done) => setTimeout(done, ANSWER, null))])
  test.value ??= now
}

async function close({ last }) {
  closeHeard(true)
  const [lost] = await Promise.all([save(), last && findTest()])
  const runs = await Promise.all(layout.tabs.filter((tab) => tab.runs).map(async (tab) => [nameOf(tab.at).full, (await programsOf(tab)).join(', ')].filter(Boolean).join(': ')))
  if (!lost.length && !runs.length && !(last && (test.value || working.value.length + checks.value.length))) return leave(last)
  closeHeard(false)
  asking.value = { last, lost, runs }
}

async function closeAnyway() {
  const { last } = asking.value
  asking.value = null
  closeHeard(true)
  await save()
  leave(last)
}

/** The engine ends with the last window, and an order that is cut off would leave files half changed. */
async function leave(last) {
  if (last) {
    const finished = ask('finished').catch(() => {})
    const soon = await Promise.race([finished.then(() => true), new Promise((done) => setTimeout(done, QUICK, false))])
    if (!soon) {
      // From here on the person decides how long to wait.
      closeHeard(false)
      writing.value = true
      await finished
      if (!writing.value) return
    }
  }
  closeNow()
}

const noTest = () => (test.value = null)
// A test ends with its engine, too.
const ears = [on('close', close), on('evaluate.started', (now) => (test.value = now)), on('evaluate.finished', noTest), on('engine', noTest)]
onUnmounted(() => ears.forEach((stop) => stop()))
</script>

<template>
  <Dialog v-if="slow" :title="t('saving')">
    <p>{{ t('savingText') }}</p>
    <template #actions><Button @click="closeNow">{{ t('now') }}</Button></template>
  </Dialog>
  <Dialog v-else-if="writing" :title="t('files')" @close="writing = false">
    <p class="numbers">{{ back ? t('back', back) : t('filesText') }}</p>
    <p v-if="back">{{ t('backAnyway') }}</p>
    <template #actions>
      <Button @click="writing = false">{{ t('cancel') }}</Button>
      <Button @click="closeNow">{{ t('close') }}</Button>
    </template>
  </Dialog>
  <Dialog v-else-if="asking" :title="t(asking.last ? 'app' : 'window')" @close="asking = null">
    <section v-for="{ text, names } in groups" :key="text">
      <p>{{ text }}</p>
      <ul>
        <li v-for="(name, n) in names.slice(0, MOST)" :key="n" class="clip" :title="name">{{ name }}</li>
        <li v-if="names.length > MOST" class="muted">{{ t('more', { n: names.length - MOST }) }}</li>
      </ul>
    </section>
    <p v-if="!groups.length">{{ t('done') }}</p>
    <template #actions>
      <Button @click="asking = null">{{ t('cancel') }}</Button>
      <Button :kind="groups.length ? 'danger' : 'primary'" @click="closeAnyway">{{ t(groups.length ? 'close' : 'shut') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

ul {
  padding: 0;
  list-style: none;
}

li {
  padding: var(--space-4) var(--space-12);
  border-inline-start: var(--border-thick) solid var(--color-border-control);
  font-weight: var(--weight-medium);
}
</style>
