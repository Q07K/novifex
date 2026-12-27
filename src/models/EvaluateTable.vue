<script setup>
// One row for each model. A row opens to show its tasks, its days and every single run.
import { ChevronDown, ChevronRight } from '../ui/icons.js'
import { computed, ref, useId } from 'vue'
import { words } from '../words.js'
import EvaluateBar from './EvaluateBar.vue'
import EvaluateModel from './EvaluateModel.vue'
import { duration, place } from './evaluate-words.js'
import { tests } from './evaluate.js'

defineProps({ groups: { type: Array, required: true } })
const emit = defineEmits(['again'])
/** The keys of the models that are shown side by side. */
const picked = defineModel({ type: Array, required: true })
const t = words({
  en: {
    pick: 'Compare',
    pickOne: 'Compare {model}',
    model: 'Model',
    points: 'Points',
    finished: 'Finished by itself',
    time: 'Time per task',
    speed: 'Tokens per second',
    calls: 'Wrong tool calls',
    of: '{n} of {all}',
    runs: '{tasks} of {all} tasks, {often}',
    once: 'once each',
    each: '{n} times each',
    between: '{a} to {b} times',
    pointsHint: 'How many of the hidden checks were right, 0 to 100. Every task counts the same.',
    finishedHint: 'The model said by itself that it was finished. The others ran into a limit or an error.',
    speedHint: 'How fast it writes. A token is a short word or a piece of one. "–" means that the server sent everything at once.',
    callsHint: 'Calls that failed, for example because the file or the text to change does not exist.',
  },
  ko: {
    pick: '비교',
    pickOne: '{model} 비교하기',
    model: '모델',
    points: '점수',
    finished: '스스로 끝냄',
    time: '과제당 시간',
    speed: '초당 토큰',
    calls: '잘못된 도구 호출',
    of: '{all}번 중 {n}번',
    runs: '과제 {all}개 중 {tasks}개, {often}',
    once: '한 번씩',
    each: '{n}번씩',
    between: '{a}~{b}번씩',
    pointsHint: '숨겨 둔 확인 항목 가운데 맞은 비율입니다. 0점에서 100점까지이고, 과제마다 똑같이 칩니다.',
    finishedHint: '모델이 스스로 다 했다고 말한 횟수입니다. 나머지는 한도나 오류로 끝났습니다.',
    speedHint: '글을 쓰는 속도입니다. 토큰은 짧은 낱말이나 낱말의 한 조각입니다. "–"는 서버가 한꺼번에 보내서 잴 수 없었다는 뜻입니다.',
    callsHint: '없는 파일을 열거나 없는 글을 바꾸려 하는 것처럼 실패한 호출입니다.',
  },
})
const id = useId()
const opened = ref('')
const columns = computed(() => [
  { name: 'points', hint: t('pointsHint') },
  { name: 'finished', hint: t('finishedHint') },
  { name: 'time' },
  { name: 'speed', hint: t('speedHint') },
  { name: 'calls', hint: t('callsHint') },
])
function often([a, b]) {
  if (a !== b) return t('between', { a, b })
  return a === 1 ? t('once') : t('each', { n: a })
}
const all = computed(() => tests.tasks.length)
const toggle = (key) => (picked.value = picked.value.includes(key) ? picked.value.filter((k) => k !== key) : [...picked.value, key])
</script>

<template>
  <table>
    <thead>
      <tr>
        <th v-if="groups.length > 1" scope="col">{{ t('pick') }}</th>
        <th scope="col">{{ t('model') }}</th>
        <th v-for="column in columns" :key="column.name" scope="col" :title="column.hint">{{ t(column.name) }}</th>
      </tr>
    </thead>
    <tbody v-for="(group, n) in groups" :key="group.key">
      <tr class="model">
        <td v-if="groups.length > 1" class="pick"><input type="checkbox" :checked="picked.includes(group.key)" :aria-label="t('pickOne', { model: group.model })" @change="toggle(group.key)" /></td>
        <td class="name">
          <button type="button" class="row" :aria-expanded="opened === group.key" :aria-controls="`${id}-row-${n}`" @click="opened = opened === group.key ? '' : group.key">
            <component :is="opened === group.key ? ChevronDown : ChevronRight" :size="16" aria-hidden="true" />
            <span class="text">
              <span class="clip title" :title="group.model">{{ group.model }}</span>
              <span class="clip muted caption">{{ place(group) }}</span>
            </span>
          </button>
        </td>
        <td :data-label="t('points')">
          <EvaluateBar :points="group.points" strong />
          <span class="muted caption">{{ t('runs', { tasks: Object.keys(group.tasks).length, all, often: often(group.often) }) }}</span>
        </td>
        <td :data-label="t('finished')" class="numbers">{{ t('of', { n: group.finished, all: group.records.length }) }}</td>
        <td :data-label="t('time')" class="numbers">{{ duration(group.seconds) }}</td>
        <td :data-label="t('speed')" class="numbers">{{ group.speed == null ? '–' : group.speed.toFixed(1) }}</td>
        <td :data-label="t('calls')" class="numbers">{{ t('of', { n: group.failed, all: group.calls }) }}</td>
      </tr>
      <tr v-if="opened === group.key" :id="`${id}-row-${n}`">
        <td :colspan="groups.length > 1 ? 7 : 6" class="more"><EvaluateModel :group="group" @again="emit('again', { server: group.server, model: group.model })" /></td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped src="./evaluate-table.css"></style>
