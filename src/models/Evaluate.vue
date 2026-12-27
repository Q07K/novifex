<script setup>
// How good and how fast the person's models are on this computer. The results stay and pile up.
import { ChartNoAxesColumn, Check, Copy, Play, X } from '../ui/icons.js'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { fromEngine } from '../engine-words.js'
import { open } from '../layout/layout.js'
import { attempt, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Pane from '../ui/Pane.vue'
import Switches from '../ui/Switches.vue'
import { words } from '../words.js'
import EvaluateCompare from './EvaluateCompare.vue'
import EvaluateNow from './EvaluateNow.vue'
import EvaluateStart from './EvaluateStart.vue'
import EvaluateTable from './EvaluateTable.vue'
import EvaluateUsed from './EvaluateUsed.vue'
import { duration, place, t as common } from './evaluate-words.js'
import { asText, models } from './evaluate-results.js'
import { load, tests } from './evaluate.js'

defineProps({ at: { type: Object, required: true } })
const t = words({
  en: {
    title: 'Model tests',
    tests: 'Tests',
    used: 'Real work',
    start: 'New test',
    loading: 'Loading the results…',
    again: 'Try again',
    dismiss: 'Close this message',
    empty: 'How good are your models?',
    emptyText: 'Let a model do up to eight small jobs on this computer, such as repairing a file or renaming a function in a whole project. Then you see how much it gets right, how fast it is, and which of your models does it best.',
    first: 'Start the first test',
    connect: 'Connect a model',
    connectText: 'You need a model server first.',
    waiting: 'The first result appears here when its task is finished.',
    results: 'Results',
    copy: 'Copy as text',
    copied: 'Copied',
    honest: 'These are small tests, not a benchmark. They show how a model does with this app, this server and these settings. One run is not proof: the same model can do better or worse next time.',
    compare: 'Side by side',
    model: 'Model',
    server: 'Server',
    points: 'Points of 100',
    tasks: 'Tasks',
    runs: 'Runs',
    finished: 'Finished by itself',
    time: 'Time per task',
    speed: 'Tokens per second',
    calls: 'Wrong tool calls',
    of: '{n} of {all}',
  },
  ko: {
    title: '모델 시험',
    tests: '시험',
    used: '실제 작업',
    start: '새 시험',
    loading: '결과를 불러오는 중…',
    again: '다시 시도',
    dismiss: '이 알림 닫기',
    empty: '내 모델은 얼마나 잘할까요?',
    emptyText: '파일 고치기, 프로젝트 전체에서 함수 이름 바꾸기 같은 작은 일을 여덟 개까지 이 컴퓨터에서 시켜 봅니다. 얼마나 맞게 했는지, 얼마나 빠른지, 어느 모델이 가장 잘하는지 볼 수 있습니다.',
    first: '첫 시험 시작',
    connect: '모델 연결하기',
    connectText: '먼저 모델 서버가 필요합니다.',
    waiting: '첫 과제가 끝나면 결과가 여기에 나옵니다.',
    results: '결과',
    copy: '글로 복사',
    copied: '복사함',
    honest: '작은 시험이고, 공식 성능 평가가 아닙니다. 이 앱, 이 서버, 이 설정에서 어떤지만 보여 줍니다. 한 번 해 본 것은 증거가 못 됩니다. 같은 모델도 다음에는 더 잘하거나 못할 수 있습니다.',
    compare: '나란히 보기',
    model: '모델',
    server: '서버',
    points: '점수(100점 만점)',
    tasks: '과제',
    runs: '실행',
    finished: '스스로 끝냄',
    time: '과제당 시간',
    speed: '초당 토큰',
    calls: '잘못된 도구 호출',
    of: '{all}번 중 {n}번',
  },
})

const view = ref('tests')

const groups = computed(() => models(tests.records))
/** Until the person chooses, the best three. */
const chosen = ref(null)
const picked = computed({
  get: () => chosen.value ?? groups.value.slice(0, 3).map((g) => g.key),
  set: (keys) => (chosen.value = keys),
})
const compared = computed(() => groups.value.filter((g) => picked.value.includes(g.key)))
const connected = computed(() => state.settings.values.servers?.length > 0)
/** The dialog for a new test: the model it starts with, or null when it is closed. */
const starting = ref(null)
const copied = ref(false)

function begin(pick) {
  if (connected.value) starting.value = pick
  else open({ pane: 'settings', page: 'servers' })
}

function copy() {
  const head = [t('model'), t('server'), t('points'), t('tasks'), t('runs'), t('finished'), t('time'), t('speed'), t('calls')]
  const rows = groups.value.map((g) => [
    g.model, place(g), Math.round(g.points), t('of', { n: Object.keys(g.tasks).length, all: tests.tasks.length }), g.records.length, t('of', { n: g.finished, all: g.records.length }), duration(g.seconds),
    g.speed == null ? '-' : g.speed.toFixed(1), t('of', { n: g.failed, all: g.calls }),
  ])
  return attempt(async () => {
    await navigator.clipboard.writeText(asText(head, rows))
    copied.value = true
    setTimeout(() => (copied.value = false), 2000)
  })
}

onMounted(() => {
  tests.panes++
  load()
})
onUnmounted(() => tests.panes--)
</script>

<template>
  <Pane :title="t('title')">
    <template #title><Switches v-model="view" name="evaluate" :label="t('title')" :options="['tests', 'used'].map((value) => ({ value, label: t(value) }))" /></template>
    <template v-if="view === 'tests' && tests.ready && groups.length && !tests.now" #buttons>
      <Button kind="primary" :icon="Play" @click="begin({})">{{ t('start') }}</Button>
    </template>
    <div class="page" role="tabpanel" :aria-labelledby="`evaluate-${view}`">
      <EvaluateUsed v-if="view === 'used'" />
      <Banner v-else-if="tests.broken" tone="danger" :text="tests.broken"><Button @click="load">{{ t('again') }}</Button></Banner>
      <p v-else-if="!tests.ready" class="muted" role="status">{{ t('loading') }}</p>
      <template v-else>
        <EvaluateNow v-if="tests.now" />
        <Banner v-if="tests.ended" tone="warning" :text="common('endedEarly', { why: fromEngine(tests.ended) })">
          <Button kind="quiet" :icon="X" :label="t('dismiss')" @click="tests.ended = ''" />
        </Banner>
        <template v-if="groups.length">
          <section class="part">
            <div class="head">
              <h3>{{ t('results') }}</h3>
              <Button kind="quiet" size="small" :icon="copied ? Check : Copy" @click="copy">{{ t(copied ? 'copied' : 'copy') }}</Button>
            </div>
            <EvaluateTable v-model="picked" :groups="groups" @again="begin" />
            <p class="muted honest">{{ t('honest') }}</p>
          </section>
          <section v-if="compared.length > 1" class="part">
            <h3>{{ t('compare') }}</h3>
            <EvaluateCompare :groups="compared" />
          </section>
        </template>
        <p v-else-if="tests.now" class="muted">{{ t('waiting') }}</p>
        <Empty v-else :icon="ChartNoAxesColumn" :title="t('empty')" :text="t('emptyText')">
          <Button v-if="connected" kind="primary" :icon="Play" @click="begin({})">{{ t('first') }}</Button>
          <template v-else>
            <p class="full">{{ t('connectText') }}</p>
            <Button kind="primary" @click="begin({})">{{ t('connect') }}</Button>
          </template>
        </Empty>
      </template>
    </div>
    <EvaluateStart v-if="starting" :pick="starting" @close="starting = null" />
  </Pane>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-24);
  max-width: 1080px;
  margin: 0 auto;
  padding: calc(var(--space-24) + var(--space-12)) var(--space-24) var(--space-24);
  container-type: inline-size;
}

.part {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-12);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-8);
}

.honest {
  max-width: var(--layout-reading);
}

.full {
  width: 100%;
}
</style>
