<script setup>
// A check while it runs and after it: an entry of `checks` in check.js.
import { LoaderCircle } from '../ui/icons.js'
import { computed, onUnmounted, ref } from 'vue'
import Banner from '../ui/Banner.vue'
import { words } from '../words.js'
import { STEPS } from './check.js'
import Findings from './Findings.vue'
import { worst } from './findings.js'

const props = defineProps({ check: { type: Object, required: true } })
const t = words({
  en: {
    look: 'Looking for the server and its models',
    wait: 'Waiting: a chat is using this server right now',
    answer: 'Letting the model count to 40',
    tools: 'Asking the model to read a file',
    result: 'Giving it the content and asking about it',
    many: 'Sending several requests at the same time',
    step: 'Step {n} of {of}',
    seconds: '{n} s',
    loading: 'The server may still be loading the model. A large one can take a few minutes the first time.',
    slow: 'This takes longer than usual. The server may be slow or busy.',
    good: 'This model is ready for work.',
    warning: 'This works. The points below would make it better.',
    bad: 'This will not work well yet. Look at the points below.',
    stopped: 'Stopped. This is what was found until then.',
    nothing: 'Stopped before anything was found.',
  },
  ko: {
    look: '서버와 모델을 찾는 중',
    wait: '다른 채팅이 이 서버를 쓰고 있어 기다리는 중',
    answer: '모델에게 40까지 세어 달라고 하는 중',
    tools: '파일을 읽어 달라고 하는 중',
    result: '파일 내용을 주고 물어보는 중',
    many: '여러 요청을 함께 보내는 중',
    step: '{of}단계 중 {n}단계',
    seconds: '{n}초',
    loading: '서버가 모델을 불러오는 중일 수 있습니다. 큰 모델은 처음에 몇 분 걸리기도 합니다.',
    slow: '보통보다 오래 걸립니다. 서버가 느리거나 바쁠 수 있습니다.',
    good: '이 모델로 바로 일할 수 있습니다.',
    warning: '쓸 수 있습니다. 아래 내용을 고치면 더 좋아집니다.',
    bad: '이대로는 일을 제대로 하기 어렵습니다. 아래 내용을 봐 주세요.',
    stopped: '멈췄습니다. 그때까지 알아낸 내용입니다.',
    nothing: '아무것도 알아내기 전에 멈췄습니다.',
  },
})

const now = ref(Date.now())
const clock = setInterval(() => (now.value = Date.now()), 1000)
onUnmounted(() => clearInterval(clock))
const seconds = computed(() => Math.max(0, Math.floor((now.value - props.check.since) / 1000)))
const place = computed(() => Math.max(1, STEPS.indexOf(props.check.step) + 1))
const level = computed(() => worst(props.check.findings))
const tones = { good: 'success', warning: 'warning', bad: 'danger' }
</script>

<template>
  <div class="check">
    <Banner v-if="check.error" tone="danger" :text="check.error" />
    <Banner v-else-if="!check.running && check.stopped" :text="t(check.findings.length ? 'stopped' : 'nothing')" />
    <Banner v-else-if="!check.running" :tone="tones[level]" :text="t(level)" />
    <Findings :findings="check.findings">
      <li v-if="check.running" class="now" role="status">
        <LoaderCircle :size="16" aria-hidden="true" />
        <div>
          <p>{{ t(check.step) }}</p>
          <p class="caption muted numbers" aria-live="off">{{ t('step', { n: place, of: STEPS.length }) }}<template v-if="seconds > 1"> · {{ t('seconds', { n: seconds }) }}</template></p>
          <p v-if="seconds > 14 && check.step !== 'wait'" class="muted">{{ t(check.step === 'answer' ? 'loading' : 'slow') }}</p>
        </div>
      </li>
    </Findings>
  </div>
</template>

<style scoped>
.check {
  display: grid;
  gap: var(--space-16);
}

.now {
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr);
  gap: var(--space-8);
}

.now > svg {
  margin-top: var(--space-2);
  color: var(--color-info);
  animation: turn 1s linear infinite;
}

@keyframes turn {
  to {
    rotate: 360deg;
  }
}
</style>
