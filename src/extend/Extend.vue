<script setup>
// Skills, plugins and MCP servers: what is there, where it comes from, whether it is on and what it costs.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { choicesOf, COMMANDS } from '../chat/commands.js'
import { ask, on } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { attempt, state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Pane from '../ui/Pane.vue'
import Switches from '../ui/Switches.vue'
import { language, words } from '../words.js'
import McpList from './McpList.vue'
import PluginList from './PluginList.vue'
import SkillList from './SkillList.vue'

const props = defineProps({ at: { type: Object, required: true } })
const t = words({
  en: {
    title: 'Extensions',
    skills: 'Skills',
    plugins: 'Plugins',
    mcp: 'MCP servers',
    search: 'Search',
    loading: 'Reading what is there…',
    again: 'Try again',
    free: 'Right now, nothing here is added to your requests.',
    cost: 'What is on takes about {n} tokens of every request.',
    when: 'Turning something on counts for new chats. Turning it off counts at once.',
  },
  ko: {
    title: '확장',
    skills: '스킬',
    plugins: '플러그인',
    mcp: 'MCP 서버',
    search: '찾기',
    loading: '무엇이 있는지 읽는 중…',
    again: '다시 시도',
    free: '지금은 요청에 더해지는 것이 없습니다.',
    cost: '켜 둔 것이 요청마다 약 {n}토큰을 차지합니다.',
    when: '켠 것은 새 채팅부터 쓰이고, 끈 것은 바로 멈춥니다.',
  },
})
const PARTS = ['skills', 'plugins', 'mcp']

const folder = ref(props.at.folder ?? '')
const folders = computed(() => {
  const main = Object.values(state.cards).filter((card) => card.kind === 'main').sort((a, b) => b.changed - a.changed)
  return [...new Set([folder.value, props.at.folder, ...main.map((card) => card.folder)].filter(Boolean))].slice(0, 20)
})
folder.value ||= folders.value[0] ?? ''
const part = ref('skills')
const search = ref('')
const list = ref(null)
const broken = ref('')
let asked = 0

async function load() {
  const mine = ++asked
  try {
    const answer = await ask('extend', 'list', { folder: folder.value })
    if (mine === asked) [list.value, broken.value] = [answer, '']
  } catch (error) {
    if (mine === asked) broken.value = error.message
  }
}
watch(folder, load, { immediate: true })
watch(() => props.at.folder, (path) => path && (folder.value = path))

// A chat may start or end a server, and files may change while the person is in another program.
let soon = 0
const later = () => {
  clearTimeout(soon)
  soon = setTimeout(load, 400)
}
const quiet = on('chat.card', later)
onMounted(() => window.addEventListener('focus', later))
onUnmounted(() => {
  quiet()
  clearTimeout(soon)
  window.removeEventListener('focus', later)
})

const turn = (kind, name, wanted) => attempt(() => ask('extend', 'turn', { kind, name, on: wanted, folder: folder.value })).then(load)

/** What to type for each skill, by path. One that is off has its short name. */
const calls = computed(() => {
  const names = choicesOf({ commands: COMMANDS.map((name) => ({ name })), skills: list.value.skills.filter((skill) => skill.on) })
  return new Map(names.map(({ path, name }) => [path, name]))
})
const fits = (...texts) => {
  const text = texts.join(' ').toLowerCase()
  return search.value.toLowerCase().split(/\s+/).every((word) => text.includes(word))
}
// What a plugin brings is listed here once the plugin is on. Until then, its details show it.
// One that an earlier version let in under a name of the app does not hide what is not from a plugin.
const offPlugins = computed(() => new Set(list.value.plugins.filter((plugin) => !plugin.on && !['app', 'person', 'project'].includes(plugin.name)).map((plugin) => plugin.name)))
const shown = computed(() => list.value && ({
  skills: list.value.skills.filter((s) => !offPlugins.value.has(s.from) && fits(s.name, s.about, s.from)),
  plugins: list.value.plugins.filter((p) => fits(p.name, p.about, p.source)),
  mcp: list.value.mcp.filter((m) => !offPlugins.value.has(m.from) && fits(m.server.name, m.server.command, ...(m.server.args ?? []), m.server.url)),
}))
</script>

<template>
  <Pane class="extend" :title="t('title')">
    <template #title><Switches v-model="part" name="extend" :label="t('title')" :options="PARTS.map((value) => ({ value, label: t(value), count: shown?.[value].length }))" /></template>
    <template v-if="list" #buttons><input v-model="search" type="search" class="input search" :placeholder="t('search')" :aria-label="t('search')" /></template>
    <div class="inside" role="tabpanel" :aria-labelledby="`extend-${part}`">
      <Banner v-if="broken" tone="danger" :text="broken"><Button @click="load">{{ t('again') }}</Button></Banner>
      <p v-else-if="!list" class="muted" role="status">{{ t('loading') }}</p>
      <template v-if="list">
        <Banner v-for="problem in list.problems" :key="problem" tone="danger" :text="fromEngine(problem)"><Button @click="load">{{ t('again') }}</Button></Banner>
        <p class="muted caption">{{ list.cost ? t('cost', { n: list.cost.toLocaleString(language) }) : t('free') }} {{ t('when') }}</p>
        <SkillList v-if="part === 'skills'" v-model:folder="folder" :skills="shown.skills" :calls="calls" :folders="folders" :place="list.place" :searching="!!search" @turn="turn" />
        <PluginList v-else-if="part === 'plugins'" :plugins="shown.plugins" :all="list" :searching="!!search" @turn="turn" @changed="load" />
        <McpList v-else :servers="shown.mcp" :all="list.mcp" :folder="folder" :searching="!!search" @turn="turn" @changed="load" />
      </template>
    </div>
  </Pane>
</template>

<style scoped>
.extend {
  container-type: inline-size;
}

.inside {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-20);
  max-width: 880px;
  margin: 0 auto;
  padding: var(--space-20) var(--space-24) var(--space-40);
}

/* In a narrow pane it leaves the room to the switches. */
.search {
  width: clamp(96px, 100cqi - 304px, 200px);
}
</style>
