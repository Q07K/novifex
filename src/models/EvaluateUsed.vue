<script setup>
// What real work says about the models: the numbers of all chats on this computer, for each model and server.
import { Check, ChevronDown, ChevronRight, Copy, MessageSquare } from '../ui/icons.js'
import { computed, onMounted, onUnmounted, ref, useId, watch } from 'vue'
import { ask, on } from '../engine.js'
import { attempt } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import { language, words } from '../words.js'
import { asText, jobs, unchecked } from './evaluate-results.js'
import { host } from './evaluate-words.js'
import Select from '../ui/Select.vue'

const t = words({
  en: {
    period: 'Period',
    d7: 'Last 7 days',
    d30: 'Last 30 days',
    d0: 'All',
    loading: 'Reading the chats…',
    again: 'Try again',
    copy: 'Copy as text',
    copied: 'Copied',
    unfair: 'This is no fair comparison between models, because each one had other jobs. The tests are for that.',
    stays: 'The numbers come from the chats on this computer and stay here. If you delete a chat, its numbers go too.',
    empty: 'No work in this time',
    emptyText: 'As soon as a model works for you in a chat, you see here how its jobs ended, what went wrong and how fast it was.',
    model: 'Model',
    server: 'Server',
    chats: 'Chats',
    jobs: 'Jobs',
    jobsHint: 'A job is a message of yours and the work until the model is finished, you stop it or it breaks off. Side questions and work for helpers count too.',
    inChats: 'in {n} chats',
    inChat: 'in 1 chat',
    ended: 'How they ended',
    endedHint: 'Finished means only that the model said so. Whether the work is right is known only if the command that checks the project ran last, after every change and every other command.',
    finished: 'finished',
    stopped: 'stopped by you',
    failed: 'error',
    open: 'still open',
    passed: 'check passed',
    refuted: 'check failed',
    unchecked: 'not checked',
    calls: 'Failed tool calls',
    callsHint: 'For example a file that does not exist. What you did not allow does not count, and neither does a command that ended with an error.',
    of: '{n} of {all}',
    wait: 'First word',
    waitHint: 'The usual time from a request to the first word. A job has many requests. "–" means that it was not measured yet.',
    seconds: '{n} s',
    speed: 'Tokens per second',
    writes: 'writes {n}',
    reads: 'reads {n}',
    speedHint: 'A token is a short word or a piece of one. How fast it reads is only known if the server says how much it still remembered.',
    old: 'Chats from before this was measured have no times.',
    misfits: 'Edits that did not fit the file',
    commands: 'Commands that ended with an error',
    commandsHint: 'That can be right, for example for a test that fails.',
    read: 'Tokens read',
    cached: '{n} of them still remembered by the server',
    written: 'Tokens written',
    space: 'Times older parts of a chat had to go to make space',
    troubles: 'Tools that failed most',
    times: '{n} times',
    once: 'once',
    fine: 'No tool failed.',
    guests: 'Other agent programs',
    guestsText: 'They work with models of their own, so there are only counts here.',
    guestModel: 'its own choice of model',
    guest: 'chats: {chats}, jobs: {jobs}',
  },
  ko: {
    period: '기간',
    d7: '지난 7일',
    d30: '지난 30일',
    d0: '전체',
    loading: '채팅을 읽는 중…',
    again: '다시 시도',
    copy: '글로 복사',
    copied: '복사함',
    unfair: '모델마다 맡은 일이 달라서 모델끼리 공정하게 비교한 것이 아닙니다. 비교는 시험으로 하세요.',
    stays: '이 컴퓨터의 채팅에서 모은 숫자이고, 밖으로 나가지 않습니다. 채팅을 지우면 그 숫자도 지워집니다.',
    empty: '이 기간에는 한 일이 없습니다',
    emptyText: '채팅에서 모델에게 일을 맡기면 일이 어떻게 끝났는지, 무엇이 잘못됐는지, 얼마나 빨랐는지 여기에 쌓입니다.',
    model: '모델',
    server: '서버',
    chats: '채팅',
    jobs: '일',
    jobsHint: '일 하나는 내가 보낸 메시지부터 모델이 끝내거나, 내가 멈추거나, 오류로 끊길 때까지입니다. 곁질문과 도우미가 한 일도 셉니다.',
    inChats: '채팅 {n}개에서',
    inChat: '채팅 1개에서',
    ended: '어떻게 끝났나',
    endedHint: '끝냄은 모델이 다 했다고 말했다는 뜻일 뿐입니다. 맞게 했는지는 수정과 다른 명령이 다 끝난 뒤에 프로젝트를 확인하는 명령을 돌렸을 때만 알 수 있습니다.',
    finished: '끝냄',
    stopped: '내가 멈춤',
    failed: '오류',
    open: '안 끝남',
    passed: '확인 통과',
    refuted: '확인 실패',
    unchecked: '확인 안 함',
    calls: '실패한 도구 호출',
    callsHint: '없는 파일을 열려고 한 것 등입니다. 내가 허락하지 않은 것과, 명령이 오류로 끝난 것은 세지 않습니다.',
    of: '{all}번 중 {n}번',
    wait: '첫 글자까지',
    waitHint: '요청하고 첫 글자가 나올 때까지 보통 걸린 시간입니다. 일 하나에 요청이 여러 번 있습니다. "–"는 아직 재지 않았다는 뜻입니다.',
    seconds: '{n}초',
    speed: '초당 토큰',
    writes: '쓰기 {n}',
    reads: '읽기 {n}',
    speedHint: '토큰은 짧은 낱말이나 낱말의 한 조각입니다. 읽는 속도는 서버가 얼마나 기억하고 있었는지 알려 줄 때만 알 수 있습니다.',
    old: '시간을 재기 전의 채팅에는 걸린 시간이 없습니다.',
    misfits: '파일과 맞지 않은 수정',
    commands: '오류로 끝난 명령',
    commandsHint: '실패하는 테스트처럼, 그게 맞을 때도 있습니다.',
    read: '읽은 토큰',
    cached: '그중 서버가 기억하고 있던 것 {n}',
    written: '쓴 토큰',
    space: '자리를 만들려고 채팅의 옛 부분을 덜어 낸 횟수',
    troubles: '많이 실패한 도구',
    times: '{n}번',
    once: '1번',
    fine: '실패한 도구가 없습니다.',
    guests: '다른 에이전트 프로그램',
    guestsText: '이 프로그램들은 자기 모델을 쓰기 때문에 횟수만 보여 줍니다.',
    guestModel: '프로그램이 고른 모델',
    guest: '채팅 {chats}개, 일 {jobs}개',
  },
})

const PERIODS = [7, 30, 0]
/** 0 means all. */
const days = ref(30)
const used = ref(null)
const broken = ref('')
const opened = ref('')
const copied = ref(false)
const id = useId()

let asked = 0
async function load() {
  const mine = ++asked
  try {
    const found = await ask('evaluate', 'used', { days: days.value || null })
    if (mine === asked) [used.value, broken.value] = [found, '']
  } catch (error) {
    if (mine === asked) broken.value = error.message
  }
}
watch(days, load)

// Something is new when a chat comes to rest or goes.
let soon = 0
const later = () => (soon ||= setTimeout(() => {
  soon = 0
  load()
}, 1000))
const quiet = [on('chat.card', (card) => ['idle', 'stopped', 'failed'].includes(card.state) && later()), on('chat.removed', later)]
onMounted(load)
onUnmounted(() => {
  quiet.forEach((end) => end())
  clearTimeout(soon)
})

const keyOf = (model) => JSON.stringify([model.server, model.model])
const number = (n) => n.toLocaleString(language.value)
const of = (n, all) => (all ? t('of', { n, all }) : '–')
const speed = (n) => (n == null ? '–' : number(Math.round(n * (n < 100 ? 10 : 1)) / (n < 100 ? 10 : 1)))
const wait = (n) => (n == null ? '–' : t('seconds', { n: n.toFixed(1) }))
const list = (model, names) => names.filter((name) => model[name]).map((name) => `${t(name)} ${model[name]}`).join(' · ')
const checks = (model) => list({ ...model, unchecked: unchecked(model) }, ['passed', 'refuted', 'unchecked'])
const often = (n) => (n === 1 ? t('once') : t('times', { n }))
const times = computed(() => used.value?.models.some((model) => model.first_word == null))

function copy() {
  const names = ['finished', 'passed', 'refuted', 'unchecked', 'stopped', 'failed', 'open']
  const head = ['model', 'server', 'chats', 'jobs', ...names, 'calls', 'misfits', 'commands', 'wait'].map((name) => t(name))
  head.push(t('reads', { n: '' }).trim(), t('writes', { n: '' }).trim(), t('read'), t('written'), t('space'))
  const rows = used.value.models.map((m) => [
    m.model, host(m.server), m.chats, jobs(m), ...names.map((name) => (name === 'unchecked' ? unchecked(m) : m[name])),
    of(m.failed_calls, m.calls), of(m.misfits, m.edits), m.commands, wait(m.first_word), speed(m.reads), speed(m.writes), m.prompt, m.written, m.space,
  ])
  return attempt(async () => {
    // Whoever reads it elsewhere has to know this too.
    await navigator.clipboard.writeText(`${t(`d${days.value}`)}. ${t('unfair')}\n\n${asText(head, rows)}`)
    copied.value = true
    setTimeout(() => (copied.value = false), 2000)
  })
}
</script>

<template>
  <div class="used">
    <div class="head">
      <Select v-model="days" :aria-label="t('period')">
        <option v-for="n in PERIODS" :key="n" :value="n">{{ t(`d${n}`) }}</option>
      </Select>
      <Button v-if="!broken && used?.models.length" kind="quiet" size="small" :icon="copied ? Check : Copy" @click="copy">{{ t(copied ? 'copied' : 'copy') }}</Button>
    </div>
    <Banner v-if="broken" tone="danger" :text="broken"><Button @click="load">{{ t('again') }}</Button></Banner>
    <p v-else-if="!used" class="muted" role="status">{{ t('loading') }}</p>
    <template v-else>
      <Empty v-if="!used.models.length && !used.guests.length" :icon="MessageSquare" :title="t('empty')" :text="t('emptyText')" />
      <p v-if="used.models.length" class="muted">{{ t('unfair') }}</p>
      <table v-if="used.models.length">
        <thead>
          <tr>
            <th scope="col">{{ t('model') }}</th>
            <th scope="col" :title="t('jobsHint')">{{ t('jobs') }}</th>
            <th scope="col" :title="t('endedHint')">{{ t('ended') }}</th>
            <th scope="col" :title="t('callsHint')">{{ t('calls') }}</th>
            <th scope="col" :title="t('waitHint')">{{ t('wait') }}</th>
            <th scope="col" :title="t('speedHint')">{{ t('speed') }}</th>
          </tr>
        </thead>
        <tbody v-for="(model, n) in used.models" :key="keyOf(model)">
          <tr class="model">
            <td class="name">
              <button type="button" class="row" :aria-expanded="opened === keyOf(model)" :aria-controls="`${id}-used-${n}`" @click="opened = opened === keyOf(model) ? '' : keyOf(model)">
                <component :is="opened === keyOf(model) ? ChevronDown : ChevronRight" :size="16" aria-hidden="true" />
                <span class="text">
                  <span class="clip title" :title="model.model">{{ model.model }}</span>
                  <span class="clip muted caption">{{ host(model.server) }}</span>
                </span>
              </button>
            </td>
            <td class="numbers" :data-label="t('jobs')">
              <div>{{ jobs(model) }}<span class="under muted caption">{{ model.chats === 1 ? t('inChat') : t('inChats', { n: model.chats }) }}</span></div>
            </td>
            <td class="numbers" :data-label="t('ended')">
              <div>{{ list(model, ['finished', 'stopped', 'failed', 'open']) }}<span v-if="model.finished" class="under muted caption">{{ checks(model) }}</span></div>
            </td>
            <td class="numbers" :data-label="t('calls')">{{ of(model.failed_calls, model.calls) }}</td>
            <td class="numbers" :data-label="t('wait')">{{ wait(model.first_word) }}</td>
            <td class="numbers" :data-label="t('speed')">{{ speed(model.writes) }}</td>
          </tr>
          <tr v-if="opened === keyOf(model)" :id="`${id}-used-${n}`">
            <td colspan="6" class="more">
              <section>
                <h4>{{ t('troubles') }}</h4>
                <p v-if="!model.troubles.length" class="muted">{{ t('fine') }}</p>
                <div v-for="trouble in model.troubles" :key="trouble.tool" class="trouble">
                  <p><code>{{ trouble.tool }}</code> <span class="numbers">{{ often(trouble.times) }}</span></p>
                  <ul>
                    <li v-for="[text, count] in trouble.messages" :key="text" class="muted">{{ text }}<span v-if="count > 1" class="numbers"> · {{ often(count) }}</span></li>
                  </ul>
                </div>
              </section>
              <dl class="numbers">
                <div><dt>{{ t('misfits') }}</dt><dd>{{ of(model.misfits, model.edits) }}</dd></div>
                <div><dt>{{ t('commands') }}<span class="under muted caption">{{ t('commandsHint') }}</span></dt><dd>{{ model.commands }}</dd></div>
                <div><dt>{{ t('speed') }}</dt><dd>{{ t('reads', { n: speed(model.reads) }) }} · {{ t('writes', { n: speed(model.writes) }) }}</dd></div>
                <div><dt>{{ t('read') }}<span v-if="model.cached" class="under muted caption">{{ t('cached', { n: number(model.cached) }) }}</span></dt><dd>{{ number(model.prompt) }}</dd></div>
                <div><dt>{{ t('written') }}</dt><dd>{{ number(model.written) }}</dd></div>
                <div><dt>{{ t('space') }}</dt><dd>{{ model.space }}</dd></div>
              </dl>
            </td>
          </tr>
        </tbody>
      </table>
      <section v-if="used.guests.length">
        <h3>{{ t('guests') }}</h3>
        <ul>
          <li v-for="guest in used.guests" :key="guest.program + guest.model" class="guest">
            <span class="clip">{{ guest.program }} · {{ guest.model || t('guestModel') }}</span>
            <span class="numbers">{{ t('guest', guest) }}</span>
          </li>
        </ul>
        <p class="muted">{{ t('guestsText') }}</p>
      </section>
      <div class="muted notes">
        <p v-if="times">{{ t('old') }}</p>
        <p>{{ t('stays') }}</p>
      </div>
    </template>
  </div>
</template>

<style scoped src="./evaluate-table.css"></style>

<style scoped>
.used,
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-content: start;
  gap: var(--space-12);
}

.used {
  gap: var(--space-24);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-8);
}

.head .select {
  width: auto;
}

.under {
  display: block;
}

.more {
  padding: var(--space-8) var(--space-16) var(--space-24);
}

.more > * + * {
  margin-top: var(--space-20);
}

h4 {
  margin: 0;
  font: var(--text-ui);
  font-weight: var(--weight-medium);
}

ul {
  padding: 0;
  list-style: none;
}

.trouble li {
  padding-inline-start: var(--space-16);
  overflow-wrap: anywhere;
}

dl {
  display: grid;
  max-width: var(--layout-reading);
  margin: 0;
}

dl > div,
.guest {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-16);
  padding: var(--space-8) 0;
  border-top: var(--border-thin) solid var(--color-border);
}

dd {
  flex: none;
  margin: 0;
}

.guest > .numbers {
  flex: none;
}

.notes {
  display: grid;
  gap: var(--space-4);
  max-width: var(--layout-reading);
}
</style>
