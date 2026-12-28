<script setup>
// Chooses the model, the tasks and how often. Says what will happen and how long it takes.
import { Play } from '../ui/icons.js'
import { computed, reactive, ref, useId, watchEffect } from 'vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import Select from '../ui/Select.vue'
import ModelSelect from './ModelSelect.vue'
import { isOutside } from './address.js'
import { choices, look } from './choices.js'
import { guess } from './evaluate-results.js'
import { roughly, taskAbout, taskTitle } from './evaluate-words.js'
import { run, tests } from './evaluate.js'

/** { server, model } to start with, or {} */
const props = defineProps({ pick: { type: Object, required: true } })
const emit = defineEmits(['close'])
const t = words({
  en: {
    title: 'Test a model',
    model: 'Model',
    none: 'No server answers right now.',
    again: 'Try again',
    outside: 'This server is outside your network. The test files are made up, but the requests may cost money.',
    tasks: 'Tasks, from easy to hard',
    all: 'All',
    nothing: 'None',
    minutes: '{n} min',
    often: 'How often',
    once: 'Once',
    times: '{n} times',
    oftenHint: 'Once gives a first impression. Three times or more shows whether it was luck.',
    safe: 'Each task gets a new folder in the data folder of Novifex. The model can read and write files there and nowhere else, and it cannot run commands. A task ends after 15 minutes or 60 requests at the latest.',
    rough: 'About {time}. This is a guess for a mid-size model.',
    known: 'About {time}, going by earlier tests of this model.',
    busy: 'It gets slower if you chat with the same server meanwhile.',
    choose: 'Choose at least one task.',
    cancel: 'Cancel',
    start: 'Start',
  },
  ko: {
    title: '모델 시험하기',
    model: '모델',
    none: '지금 응답하는 서버가 없습니다.',
    again: '다시 시도',
    outside: '내 네트워크 밖의 서버입니다. 시험용 파일은 지어낸 것이지만, 요청에 돈이 들 수 있습니다.',
    tasks: '과제 (쉬운 것부터)',
    all: '모두',
    nothing: '모두 빼기',
    minutes: '{n}분',
    often: '몇 번씩',
    once: '한 번',
    times: '{n}번',
    oftenHint: '한 번이면 첫인상만 알 수 있습니다. 세 번 이상 해야 우연인지 아닌지 보입니다.',
    safe: '과제마다 Novifex 데이터 폴더 안에 새 폴더를 만듭니다. 모델은 그 안의 파일만 읽고 쓸 수 있고, 명령은 실행하지 못합니다. 한 과제는 길어도 15분이나 요청 60번에서 끝납니다.',
    rough: '약 {time}. 중간 크기 모델에 맞춘 어림입니다.',
    known: '약 {time}. 이 모델의 지난 시험으로 어림했습니다.',
    busy: '그동안 같은 서버로 채팅하면 더 느려집니다.',
    choose: '과제를 하나 이상 고르세요.',
    cancel: '취소',
    start: '시작',
  },
})
const TIMES = [1, 3, 5, 10]
const title = useId()

const pick = ref({ server: props.pick.server ?? '', model: props.pick.model ?? '' })
const chosen = reactive(Object.fromEntries(tests.tasks.map((task) => [task.id, true])))
const times = ref(1)
const busy = ref(false)
const problem = ref('')
const silent = computed(() => choices().every((c) => !c.models.length) && choices().find((c) => c.problem)?.problem)
const ids = computed(() => tests.tasks.map((task) => task.id).filter((id) => chosen[id]))
const time = computed(() => guess(tests.tasks, ids.value, times.value, pick.value, tests.records))
const all = (on) => tests.tasks.forEach((task) => (chosen[task.id] = on))

// The first model of the person, as soon as it is known.
watchEffect(() => {
  const first = choices().find((c) => c.models.length)
  if (!pick.value.model && first) pick.value = { server: first.address, model: first.models[0] }
})

async function start() {
  busy.value = true
  problem.value = ''
  try {
    await run({ ...pick.value, tasks: ids.value, times: times.value })
    emit('close')
  } catch (error) {
    problem.value = error.message
  }
  busy.value = false
}
</script>

<template>
  <Dialog :title="t('title')" wide @close="emit('close')">
    <Banner v-if="silent" tone="danger" :text="`${t('none')} ${silent}`"><Button @click="look(true)">{{ t('again') }}</Button></Banner>
    <Field v-slot="{ id }" :label="t('model')"><ModelSelect :id="id" v-model="pick" /></Field>
    <Banner v-if="isOutside(pick.server)" tone="warning" :text="t('outside')" />
    <div class="tasks" role="group" :aria-labelledby="title">
      <div class="head">
        <span :id="title">{{ t('tasks') }}</span>
        <Button kind="quiet" size="small" @click="all(true)">{{ t('all') }}</Button>
        <Button kind="quiet" size="small" @click="all(false)">{{ t('nothing') }}</Button>
      </div>
      <Check v-for="task in tests.tasks" :key="task.id" v-model="chosen[task.id]" class="task">
        <span class="name">{{ taskTitle(task.id, tests.tasks) }}<span class="muted caption">{{ t('minutes', { n: task.minutes }) }}</span></span>
        <span class="muted">{{ taskAbout(task) }}</span>
      </Check>
    </div>
    <Field v-slot="{ id, described }" :label="t('often')" :hint="t('oftenHint')">
      <Select :id="id" v-model="times" class="times" :aria-describedby="described">
        <option v-for="n in TIMES" :key="n" :value="n">{{ n === 1 ? t('once') : t('times', { n }) }}</option>
      </Select>
    </Field>
    <p class="muted">{{ t('safe') }}</p>
    <Banner v-if="problem" tone="danger" :text="problem" />
    <template #actions>
      <p class="time" role="status">{{ ids.length ? `${t(time.known ? 'known' : 'rough', { time: roughly(time.seconds) })} ${t('busy')}` : t('choose') }}</p>
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="primary" :icon="Play" :busy="busy" :disabled="!ids.length || !pick.model" @click="start">{{ t('start') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.tasks {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
  gap: 0 var(--space-24);
}

.head {
  display: flex;
  grid-column: 1 / -1;
  align-items: center;
}

.head > span {
  flex: 1;
  font-weight: var(--weight-medium);
}

.task {
  align-items: start;
  padding: var(--space-8) 0;
  border-top: var(--border-thin) solid var(--color-border);
}

.task :deep(input) {
  margin-top: var(--space-2);
}

.task :deep(span) {
  display: block;
}

.task .name {
  display: flex;
  align-items: baseline;
  gap: var(--space-8);
}

.times {
  max-width: 160px;
}

.time {
  flex: 1 1 240px;
  align-self: center;
}
</style>
