<script setup>
// Everything about one model: its tasks, its days and its runs, each with the chat to read what happened.
import { MessageSquare, RotateCw, TriangleAlert } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { fromEngine } from '../engine-words.js'
import { open } from '../layout/layout.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import { language, words } from '../words.js'
import EvaluateBar from './EvaluateBar.vue'
import { byDay, pointsOf, program } from './evaluate-results.js'
import { check, day, duration, taskTitle } from './evaluate-words.js'
import { tests } from './evaluate.js'

/** One entry of `models` in evaluate-results.js. */
const props = defineProps({ group: { type: Object, required: true } })
const emit = defineEmits(['again'])
const t = words({
  en: {
    again: 'Test again',
    firstWord: 'It usually took {time} until the first word came.',
    seconds: '{n} seconds',
    server: 'Server',
    context: '{n} tokens of context',
    by_server: 'as the server said',
    by_settings: 'as you set it',
    by_app: 'chosen by the app',
    noFacts: 'Nothing is noted about the server of these tests.',
    tasks: 'By task',
    count: '{n} runs',
    one: '1 run',
    days: 'Over time',
    daysHint: 'A day counts only the tasks that ran on it, and a new version of the app can change the points too.',
    dayTasks: '{n} tasks',
    dayTask: '1 task',
    version: 'app {version}',
    all: 'Every run',
    right: '{passed} of {checks} right',
    ended: 'Not finished',
    missed: 'Missed: {what}',
    more: 'and {n} more',
    calls: 'tool calls: {calls}, wrong: {failed}',
    chat: 'Read the chat',
    older: 'Show {n} older ones',
  },
  ko: {
    again: '다시 시험',
    firstWord: '첫 글자가 나오기까지 보통 {time} 걸렸습니다.',
    seconds: '{n}초',
    server: '서버',
    context: '컨텍스트 {n}토큰',
    by_server: '서버가 알려 준 크기',
    by_settings: '설정에서 정한 크기',
    by_app: '앱이 정한 크기',
    noFacts: '이 시험에는 적어 둔 서버 정보가 없습니다.',
    tasks: '과제별',
    count: '{n}번',
    one: '1번',
    days: '날짜별',
    daysHint: '그날 한 과제만 셉니다. 앱 버전이 바뀌어도 점수가 달라질 수 있습니다.',
    dayTasks: '과제 {n}개',
    dayTask: '과제 1개',
    version: '앱 {version}',
    all: '모든 실행',
    right: '{checks}개 중 {passed}개 맞음',
    ended: '못 끝냄',
    missed: '놓친 것: {what}',
    more: '그 밖에 {n}개',
    calls: '도구 호출 {calls}번, 잘못된 호출 {failed}번',
    chat: '채팅 읽기',
    older: '이전 것 {n}개 더 보기',
  },
})
const PAGE = 10

/** "llama.cpp b6000 · Q4_K_M · 32,768 tokens of context (as the server said)" */
const facts = computed(() => {
  const { about, programs, window } = props.group
  if (!about?.window_from) return t('noFacts')
  const context = `${t('context', { n: window.toLocaleString(language.value) })} (${t(`by_${about.window_from}`)})`
  return `${t('server')}: ` + [programs.join(', '), about.quant, context].filter(Boolean).join(' · ')
})

const title = (task) => taskTitle(task, tests.tasks)
const tasks = computed(() => Object.entries(props.group.tasks).sort(([a], [b]) => place(a) - place(b)))
const place = (id) => tests.tasks.findIndex((task) => task.id === id)
const days = computed(() => byDay(props.group.records))
const shown = ref(PAGE)
const runs = computed(() => props.group.records.toReversed())
function missed(list) {
  const some = list.slice(0, 4).map(check).join(', ')
  return t('missed', { what: list.length > 4 ? `${some}, ${t('more', { n: list.length - 4 })}` : some })
}
</script>

<template>
  <div class="details">
    <div class="top">
      <div class="muted">
        <p>{{ facts }}</p>
        <p v-if="group.firstWord != null">{{ t('firstWord', { time: t('seconds', { n: group.firstWord.toFixed(1) }) }) }}</p>
      </div>
      <Button size="small" :icon="RotateCw" :disabled="Boolean(tests.now)" @click="emit('again')">{{ t('again') }}</Button>
    </div>
    <div class="charts">
      <section>
        <h4>{{ t('tasks') }}</h4>
        <ul class="bars">
          <li v-for="[id, task] in tasks" :key="id">
            <span class="clip" :title="title(id)">{{ title(id) }}</span>
            <EvaluateBar :points="task.points" />
            <span class="muted caption numbers">{{ task.runs === 1 ? t('one') : t('count', { n: task.runs }) }}</span>
          </li>
        </ul>
      </section>
      <section v-if="days.length > 1">
        <h4>{{ t('days') }}</h4>
        <ul class="bars">
          <li v-for="one in days.slice(0, 8)" :key="one.at">
            <span class="clip">{{ day(one.at) }}</span>
            <EvaluateBar :points="one.points" />
            <span class="muted caption numbers">{{ one.tasks === 1 ? t('dayTask') : t('dayTasks', { n: one.tasks }) }} · {{ t('version', { version: one.engine }) }}</span>
          </li>
        </ul>
        <p class="muted caption">{{ t('daysHint') }}</p>
      </section>
    </div>
    <section>
      <h4>{{ t('all') }}</h4>
      <ul>
        <li v-for="run in runs.slice(0, shown)" :key="run.chat" class="run">
          <div class="what">
            <p><strong>{{ title(run.task) }}</strong> · {{ t('right', run) }}</p>
            <p class="muted caption numbers">{{ day(run.at, true) }} · {{ duration(run.seconds) }} · {{ t('calls', { calls: run.calls, failed: run.failed_calls }) }}<template v-if="group.programs.length > 1 && program(run)"> · {{ program(run) }}</template></p>
            <p v-if="!run.finished" class="problem"><Badge tone="warning" :icon="TriangleAlert">{{ t('ended') }}</Badge> {{ fromEngine(run.problem) }}</p>
            <p v-if="run.missed?.length" class="muted">{{ missed(run.missed) }}</p>
          </div>
          <EvaluateBar class="points" :points="pointsOf(run)" />
          <Button v-if="run.chat" kind="quiet" :icon="MessageSquare" :label="t('chat')" @click="open({ pane: 'chat', chat: run.chat, title: title(run.task) })" />
        </li>
      </ul>
      <Button v-if="runs.length > shown" size="small" @click="shown += PAGE">{{ t('older', { n: Math.min(PAGE, runs.length - shown) }) }}</Button>
    </section>
  </div>
</template>

<style scoped>
.details {
  display: grid;
  gap: var(--space-20);
  padding: var(--space-8) var(--space-16) var(--space-24);
}

.top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-8);
}

.top .button {
  margin-inline-start: auto;
}

.charts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 360px), 1fr));
  gap: var(--space-20) var(--space-32);
}

section {
  display: grid;
  align-content: start;
  justify-items: start;
  gap: var(--space-8);
  min-width: 0;
}

h4 {
  margin: 0;
  font: var(--text-ui);
  font-weight: var(--weight-medium);
}

ul {
  width: 100%;
  padding: 0;
  list-style: none;
}

.bars {
  display: grid;
  grid-template-columns: fit-content(45%) minmax(96px, 1fr) max-content;
  gap: var(--space-4) var(--space-12);
}

.bars li {
  display: grid;
  grid-column: 1 / -1;
  grid-template-columns: subgrid;
  align-items: center;
  min-height: var(--control-small);
}

.run {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8) var(--space-12);
  padding: var(--space-8) 0;
  border-top: var(--border-thin) solid var(--color-border);
}

.what {
  flex: 1 1 280px;
  min-width: 0;
}

.points {
  flex: 0 1 144px;
}

strong {
  font-weight: var(--weight-medium);
}

.problem {
  overflow-wrap: anywhere;
}
</style>
