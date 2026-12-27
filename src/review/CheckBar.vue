<script setup>
// Runs the command that shows whether the project still works. It is always seen before it runs, because it may come
// from the project, and a project may come from anyone.
import { ChevronDown, ChevronUp, CircleCheck, CirclePause, CircleStop, MessageCirclePlus, OctagonX, Play } from '../ui/icons.js'
import { computed, nextTick, onUnmounted, ref, useTemplateRef, watch } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { addPiece, piece } from '../pieces.js'
import { attempt, saveSettings, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import { words } from '../words.js'

const props = defineProps({ chat: { type: String, required: true }, folder: { type: String, required: true } })
/** {command, ok, output, since, stopped, old}: kept by the pane, so that it is still there after a look at another tab. */
const run = defineModel('run', { type: Object, required: true })
const t = words({
  en: {
    label: 'Command that checks the project',
    placeholder: 'Command that checks the project, for example npm test',
    project: 'This command comes from the project. Read it before you run it.',
    run: 'Run',
    stop: 'Stop',
    running: 'Running, {n} s',
    passed: 'Passed',
    failed: 'Failed',
    stopped: 'Stopped',
    old: 'Files changed since then',
    show: 'Show the output',
    hide: 'Hide the output',
    none: 'It printed nothing.',
    bring: 'Add to the chat',
    title: 'Result of {command}',
  },
  ko: {
    label: '프로젝트를 확인하는 명령',
    placeholder: '프로젝트를 확인하는 명령. 예: npm test',
    project: '프로젝트가 정해 둔 명령입니다. 실행하기 전에 읽어 보세요.',
    run: '실행',
    stop: '멈추기',
    running: '실행 중, {n}초',
    passed: '통과',
    failed: '실패',
    stopped: '멈춤',
    old: '그 뒤에 파일이 바뀜',
    show: '출력 보기',
    hide: '출력 접기',
    none: '출력이 없습니다.',
    bring: '채팅에 넣기',
    title: '{command} 결과',
  },
})
const command = ref(run.value.command ?? '')
/** The command that the project names, if it does. */
const from = ref('')
/** What the person ran here last goes before what the settings say. */
const last = () => state.settings.values.screen?.checks?.[props.folder]
/** What it prints can be read while it runs. */
const open = ref(Boolean(run.value.since))
const seconds = ref(0)

watch(() => props.folder, () => attempt(async () => {
  const { values, from: where } = await ask('settings', 'read', { folder: props.folder })
  from.value = where.check === 'project' ? values.check : ''
  command.value ||= last() ?? values.check ?? ''
}), { immediate: true })

let clock
const count = () => (seconds.value = Math.round((Date.now() - run.value.since) / 1000))
watch(() => run.value.since, (since) => {
  clearInterval(clock)
  if (since) clock = setInterval(count, 1000)
  if (since) count()
}, { immediate: true })
onUnmounted(() => clearInterval(clock))

async function start() {
  const now = run.value
  if (!command.value.trim() || now.since) return
  if (command.value !== last()) {
    const { screen = {} } = state.settings.values
    attempt(() => saveSettings({ screen: { ...screen, checks: { ...screen.checks, [props.folder]: command.value } } }))
  }
  Object.assign(now, { command: command.value, ok: undefined, output: '', since: Date.now(), stopped: false, old: false })
  open.value = true
  await attempt(async () => {
    const { ok, output } = await ask('work', 'check', { chat: props.chat, command: now.command })
    Object.assign(now, { ok, output })
  })
  now.since = 0
  // What went well needs no look.
  if (now.ok !== false) open.value = false
}
const stop = () => attempt(async () => {
  run.value.stopped = true
  await ask('work', 'stop_check', { chat: props.chat })
})

/** Programs colour their output with characters that would only be noise here. */
const output = computed(() => (run.value.output ?? '').replace(/\x1b\[[0-9;?]*[A-Za-z]/g, ''))
/** How the command ended is said by the engine, in the last line. */
const shown = computed(() => output.value.replace(/\[[^[\]]*\]$/, (end) => fromEngine(end)))
/** The end is what matters, also while more is printed. It only stops there if the person has scrolled away. */
const box = useTemplateRef('box')
let atEnd = true
const scrolled = () => (atEnd = box.value.scrollTop + box.value.clientHeight > box.value.scrollHeight - 8)
watch([box, shown], async ([now], [before]) => {
  if (now !== before) atEnd = true
  await nextTick()
  if (!box.value) return
  if (atEnd) box.value.scrollTop = box.value.scrollHeight
  if (now !== before) box.value.parentElement.scrollIntoView({ block: 'nearest' })
}, { immediate: true, flush: 'post' })
/** Errors are mostly at the end. */
const bring = () => addPiece(props.chat, piece({ kind: 'error', title: t('title', { command: run.value.command }), text: output.value.slice(-1100) }))
</script>

<template>
  <section class="check" :aria-label="t('label')">
    <pre v-if="open && (shown || run.ok !== undefined)" ref="box" class="output" :class="{ live: run.since }" tabindex="0" @scroll.passive="scrolled">{{ shown || t('none') }}</pre>
    <form @submit.prevent="start">
      <input v-model="command" class="input" :readonly="!!run.since" :aria-label="t('label')" :placeholder="t('placeholder')" spellcheck="false" />
      <Button v-if="run.since" :icon="CircleStop" @click="stop">{{ t('stop') }}</Button>
      <Button v-else type="submit" :icon="Play" :disabled="!command.trim()">{{ t('run') }}</Button>
    </form>
    <p v-if="from && from === command && run.ok === undefined && !run.since" class="muted caption">{{ t('project') }}</p>
    <div v-if="run.since || run.ok !== undefined" class="result" role="status">
      <template v-if="run.since">
        <Badge tone="info" class="numbers">{{ t('running', { n: seconds }) }}</Badge>
        <span class="clip" />
      </template>
      <template v-else>
        <Badge v-if="run.stopped && !run.ok" :icon="CirclePause">{{ t('stopped') }}</Badge>
        <Badge v-else :tone="run.ok ? 'success' : 'danger'" :icon="run.ok ? CircleCheck : OctagonX">{{ t(run.ok ? 'passed' : 'failed') }}</Badge>
        <span class="muted clip">{{ run.old ? t('old') : run.command }}</span>
        <Button size="small" kind="quiet" :icon="MessageCirclePlus" @click="bring">{{ t('bring') }}</Button>
      </template>
      <Button size="small" kind="quiet" :icon="open ? ChevronDown : ChevronUp" :label="t(open ? 'hide' : 'show')" :aria-expanded="open" @click="open = !open" />
    </div>
  </section>
</template>

<style scoped>
.check {
  display: grid;
  gap: var(--space-8);
  padding: var(--space-8) var(--space-16);
  border-block-start: var(--border-thin) solid var(--color-border);
}

form,
.result {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

.input {
  font: var(--text-code);
}

.result .clip {
  flex: 1;
}

.output {
  /* In a low pane, the changes need their place too. */
  --most: min(240px, 35cqh);
  max-height: var(--most);
  padding: var(--space-8) var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}

/* It has its full height from the first line on, so nothing moves while more is printed. */
.live {
  min-height: var(--most);
}
</style>
