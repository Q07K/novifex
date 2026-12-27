<script setup>
// The task at work, how far everything is, and the button that ends it.
import { CircleStop, MessageSquare } from '../ui/icons.js'
import { computed, onUnmounted, ref } from 'vue'
import { open } from '../layout/layout.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { guess } from './evaluate-results.js'
import { duration, host, roughly, taskTitle } from './evaluate-words.js'
import { stop, tests } from './evaluate.js'

const t = words({
  en: {
    testing: 'Testing {model}',
    turn: '{turn} of {of}',
    since: 'for {time}',
    left: 'about {time} left',
    last: 'Before that: {task}, {passed} of {checks} right',
    read: 'Read along',
    stop: 'Stop',
    goesOn: 'It goes on if you close this tab. Stopping keeps the results so far.',
  },
  ko: {
    testing: '{model} 시험 중',
    turn: '{of}개 중 {turn}번째',
    since: '{time}째',
    left: '약 {time} 남음',
    last: '바로 앞: {task}, {checks}개 중 {passed}개 맞음',
    read: '지켜보기',
    stop: '멈추기',
    goesOn: '이 탭을 닫아도 계속합니다. 멈춰도 지금까지의 결과는 남습니다.',
  },
})
const now = computed(() => tests.now)
const title = computed(() => taskTitle(now.value.task, tests.tasks))
const clock = ref(Date.now())
const timer = setInterval(() => (clock.value = Date.now()), 1000)
onUnmounted(() => clearInterval(timer))

const spent = computed(() => (clock.value - now.value.at) / 1000)
const left = computed(() => {
  const { tasks, turn, of } = now.value
  const time = (ids) => guess(tests.tasks, ids, 1, now.value, tests.records).seconds
  const rest = Array.from({ length: of - turn }, (_, n) => tasks[(turn + n) % tasks.length])
  return time(rest) + Math.max(0, time([now.value.task]) - spent.value)
})
const last = computed(() => tests.records.findLast((r) => r.at >= now.value.since && r.model === now.value.model))

const stopping = ref(false)
async function end() {
  stopping.value = true
  await attempt(stop)
}
</script>

<template>
  <section class="now" :aria-label="t('testing', { model: now.model })">
    <div class="line">
      <div class="what">
        <h3 class="clip" :title="now.model">{{ t('testing', { model: now.model }) }}</h3>
        <p class="muted caption clip">{{ host(now.server) }}</p>
      </div>
      <Button :icon="MessageSquare" @click="open({ pane: 'chat', chat: now.chat, title })">{{ t('read') }}</Button>
      <Button :icon="CircleStop" :busy="stopping" @click="end">{{ t('stop') }}</Button>
    </div>
    <div class="track" role="progressbar" :aria-valuenow="now.turn - 1" aria-valuemin="0" :aria-valuemax="now.of" :aria-label="t('turn', now)">
      <span :style="{ width: `${(100 * (now.turn - 1)) / now.of}%` }" />
    </div>
    <p class="numbers">
      <span role="status"><strong>{{ title }}</strong> · {{ t('turn', now) }}</span> · {{ t('since', { time: duration(spent) }) }} · {{ t('left', { time: roughly(left) }) }}
    </p>
    <p v-if="last" class="muted">{{ t('last', { task: taskTitle(last.task, tests.tasks), passed: last.passed, checks: last.checks }) }}</p>
    <p class="muted">{{ t('goesOn') }}</p>
  </section>
</template>

<style scoped>
.now {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  padding-block: var(--space-12);
  border-block: var(--border-thin) solid var(--color-border);
}

.line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
}

.what {
  flex: 1 1 120px;
  min-width: 0;
}

.track {
  height: 8px;
  overflow: hidden;
  border-radius: var(--radius-4);
  background: var(--color-active);
}

.track > span {
  display: block;
  height: 100%;
  background: var(--color-accent);
  transition: width var(--duration-normal) var(--ease-out);
}

strong {
  font-weight: var(--weight-semibold);
}
</style>
