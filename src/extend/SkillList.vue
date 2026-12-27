<script setup>
// Skills by where they come from, with when to use each of them.
import { BookText, FolderOpen } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { openOutside, pickFolder } from '../host.js'
import { labelsOf } from '../projects/labels.js'
import { projectAt } from '../projects/projects.js'
import { attempt } from '../store.js'
import Badge from '../ui/Badge.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import Field from '../ui/Field.vue'
import { language, words } from '../words.js'
import { extrasIn } from '../chat/texts.js'
import { aboutOf } from './about.js'
import Select from '../ui/Select.vue'
import Item from './Item.vue'

const folder = defineModel('folder', { type: String, required: true })
const props = defineProps({
  skills: { type: Array, required: true },
  /** What to type for a skill, by its path. It differs from the name if something else has the same name. */
  calls: { type: Map, required: true },
  folders: { type: Array, required: true },
  place: { type: String, required: true },
  searching: Boolean,
})
const emit = defineEmits(['turn'])
const t = words({
  en: {
    intro: 'A skill is a text that tells the model how to do one kind of work. Type / and its name at the start of a message, then what you want.',
    project: 'Project',
    none: 'No project',
    pick: 'Choose a folder',
    from_project: 'From this project',
    from_projectNote: 'These come with the folder, so people you do not know may have written them. Only chats in this folder use them, when you type their name. The model cannot choose them itself until you allow it.',
    from_projectNone: 'This project has no skills.',
    from_person: 'Your own',
    from_personNote: 'Folders with a SKILL.md in {place}',
    from_personNone: 'You have no skills of your own yet.',
    from_app: 'Come with Novifex',
    from_plugin: 'From the plugin {name}',
    open: 'Open the folder',
    size: 'About {n} tokens when used',
    needs: 'Works with the extra tools: {tools}',
    cost: '{n} in every request',
    unusable: 'Cannot be used',
    note: 'Note',
    off: 'Off',
    typed: 'When I type /',
    offered: 'The model too (+{n} tokens)',
    when: 'When to use {name}',
    read: 'Read the text of {name}',
    close: 'Close',
    nothing: 'Nothing fits',
    nothingText: 'No skill has these words in its name or description.',
  },
  ko: {
    intro: '스킬은 한 가지 일을 어떻게 하는지 모델에게 알려 주는 글입니다. 메시지 맨 앞에 /와 이름을 쓰고, 이어서 할 일을 적으면 됩니다.',
    project: '프로젝트',
    none: '프로젝트 없음',
    pick: '폴더 고르기',
    from_project: '이 프로젝트의 스킬',
    from_projectNote: '폴더에 함께 들어 있던 것이라 모르는 사람이 썼을 수 있습니다. 이 폴더의 채팅에서 내가 이름을 쓸 때만 쓰이고, 허용하기 전에는 모델이 스스로 고르지 않습니다.',
    from_projectNone: '이 프로젝트에는 스킬이 없습니다.',
    from_person: '내 스킬',
    from_personNote: '{place} 안에서 SKILL.md가 들어 있는 폴더',
    from_personNone: '아직 내 스킬이 없습니다.',
    from_app: 'Novifex에 들어 있는 스킬',
    from_plugin: '플러그인 {name}의 스킬',
    open: '폴더 열기',
    size: '쓸 때 약 {n}토큰',
    needs: '함께 쓰는 추가 도구: {tools}',
    cost: '요청마다 {n}토큰',
    unusable: '쓸 수 없음',
    note: '참고',
    off: '끔',
    typed: '내가 /로 부를 때',
    offered: '모델도 스스로 (+{n}토큰)',
    when: '{name} 스킬을 쓰는 때',
    read: '{name} 스킬의 글 읽기',
    close: '닫기',
    nothing: '맞는 것이 없습니다',
    nothingText: '이름이나 설명에 이 낱말이 있는 스킬이 없습니다.',
  },
})
const labels = computed(() => labelsOf(props.folders, projectAt))
const number = (n) => n.toLocaleString(language.value)

const groups = computed(() => {
  const plugins = [...new Set(props.skills.map((s) => s.from))].filter((from) => !['app', 'person', 'project'].includes(from))
  const always = props.searching ? [] : ['person', ...(folder.value ? ['project'] : [])]
  return ['project', 'person', ...plugins, 'app']
    .map((from) => ({ from, plugin: plugins.includes(from), skills: props.skills.filter((s) => s.from === from) }))
    .filter(({ from, skills }) => skills.length || always.includes(from))
})
const pick = () => attempt(async () => (folder.value = (await pickFolder()) || folder.value))
const levelOf = (skill) => (skill.offered ? 'offered' : skill.on ? 'typed' : 'off')
const usable = (skill) => skill.size > 0

function choose(skill, level) {
  if (level === 'offered') return emit('turn', 'offer', skill.path, true)
  if (skill.offered && level === 'typed') return emit('turn', 'offer', skill.path, false)
  emit('turn', 'skill', skill.path, level === 'typed')
}

const reading = ref(null)
const read = (skill) => attempt(async () => (reading.value = { skill, text: await ask('extend', 'read_skill', { folder: folder.value, path: skill.path }) }))
</script>

<template>
  <div class="skills">
    <p class="muted intro">{{ t('intro') }}</p>
    <Field v-slot="{ id }" :label="t('project')">
      <div class="project">
        <Select :id="id" v-model="folder">
          <option v-for="path in folders" :key="path" :value="path" :title="path">{{ labels[path] }}</option>
          <option value="">{{ t('none') }}</option>
        </Select>
        <Button @click="pick">{{ t('pick') }}</Button>
      </div>
    </Field>
    <Empty v-if="searching && !skills.length" :icon="BookText" :title="t('nothing')" :text="t('nothingText')" />
    <section v-for="{ from, plugin, skills: some } in groups" :key="from">
      <div class="head">
        <h3>{{ plugin ? t('from_plugin', { name: from }) : t(`from_${from}`) }}</h3>
        <Button v-if="from === 'person'" kind="quiet" size="small" :icon="FolderOpen" @click="attempt(() => openOutside(place))">{{ t('open') }}</Button>
      </div>
      <p v-if="from === 'project' && some.length" class="muted note">{{ t('from_projectNote') }}</p>
      <p v-if="from === 'person'" class="muted note path">{{ t('from_personNote', { place }) }}</p>
      <p v-if="!some.length" class="muted">{{ t(`from_${from}None`) }}</p>
      <ul v-else>
        <Item v-for="skill in some" :key="skill.path">
          <template #title>
            <button type="button" class="name" :disabled="!usable(skill)" :title="t('read', { name: skill.name })" @click="read(skill)"><code>/{{ calls.get(skill.path) ?? skill.name }}</code></button>
            <Badge v-if="skill.problem" :tone="usable(skill) ? 'plain' : 'warning'">{{ t(usable(skill) ? 'note' : 'unusable') }}</Badge>
          </template>
          <p v-if="skill.about" class="about" :title="aboutOf(skill)">{{ aboutOf(skill) }}</p>
          <p v-if="skill.problem" class="muted">{{ fromEngine(skill.problem) }}</p>
          <p v-if="usable(skill)" class="muted caption numbers">
            {{ t('size', { n: number(skill.size) }) }}<template v-if="skill.offered"> · {{ t('cost', { n: number(skill.cost) }) }}</template><template v-if="skill.needs"> · {{ t('needs', { tools: extrasIn(skill.needs) }) }}</template>
          </p>
          <template #controls>
            <Select v-if="usable(skill)" class="when" :model-value="levelOf(skill)" :aria-label="t('when', { name: skill.name })" @update:model-value="choose(skill, $event)">
              <option value="off">{{ t('off') }}</option>
              <option value="typed">{{ t('typed') }}</option>
              <option value="offered">{{ t('offered', { n: number(skill.cost) }) }}</option>
            </Select>
          </template>
        </Item>
      </ul>
    </section>
    <Dialog v-if="reading" wide :title="`/${reading.skill.name}`" @close="reading = null">
      <p class="muted caption path">{{ reading.skill.path }}</p>
      <pre tabindex="0">{{ reading.text }}</pre>
      <template #actions><Button @click="reading = null">{{ t('close') }}</Button></template>
    </Dialog>
  </div>
</template>

<style scoped>
.skills,
section {
  display: grid;
  gap: var(--space-8);
}

.skills {
  gap: var(--space-24);
}

.intro,
.note {
  max-width: calc(var(--layout-reading) + var(--space-64) * 2);
}

.project {
  display: flex;
  gap: var(--space-8);
  max-width: 440px;
}

.path {
  overflow-wrap: anywhere;
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-small);
}

ul {
  padding: 0;
  list-style: none;
}

.name {
  padding: 0 var(--space-4);
  margin-inline-start: calc(-1 * var(--space-4));
  border: 0;
  --line: transparent;
  border-radius: var(--radius-4);
  background: transparent;
  color: var(--color-link);
  overflow-wrap: anywhere;
  text-align: start;
}

.name:not(:focus-visible) {
  outline: var(--border-thin) solid var(--line);
  outline-offset: calc(-1 * var(--border-thin));
}

.name:hover {
  text-decoration: underline;
}

.name:disabled {
  color: var(--color-text);
  text-decoration: none;
}

.about {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
}

.when {
  width: 232px;
}

pre {
  max-height: 56vh;
  padding: var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
