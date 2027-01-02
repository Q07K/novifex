<script setup>
// Plugins: adding one from a folder, seeing what it brings, turning it on and removing it.
import { Blocks, FolderPlus } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { pickFolder } from '../host.js'
import { attempt } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import Empty from '../ui/Empty.vue'
import { words } from '../words.js'
import { runs } from './hooks.js'
import Item from './Item.vue'
import PluginDetails from './PluginDetails.vue'

const props = defineProps({
  plugins: { type: Array, required: true },
  /** The whole list of the engine, because plugins bring skills and servers. */
  all: { type: Object, required: true },
  searching: Boolean,
})
const emit = defineEmits(['turn', 'changed'])
const t = words({
  en: {
    intro: 'A plugin is a folder that brings skills, MCP servers and hooks together. Novifex copies it and uses these three. It does not use the commands or agents of a plugin. Hooks follow the rules of Claude Code.',
    add: 'Add from a folder',
    empty: 'No plugins yet',
    emptyText: 'Choose the folder of a plugin on this computer. It holds a .claude-plugin or .novifex-plugin folder. It stays off until you have seen what it brings.',
    nothing: 'Nothing fits',
    nothingText: 'No plugin has these words in its name or description.',
    cannot: 'This folder could not be added',
    off: 'Off',
    broken: 'Has a problem',
    wait: 'Hooks need your permission',
    brings: '{skills} skills, {mcp} MCP servers, {hooks} hooks',
    from: 'Copied from {source}',
    details: 'What it brings',
    remove: 'Remove',
    removeTitle: 'Remove {name}?',
    removeText: 'The copy in Novifex and what you decided about it go away. The folder it came from stays as it is.',
    cancel: 'Cancel',
  },
  ko: {
    intro: '플러그인은 스킬, MCP 서버, 훅을 함께 담은 폴더입니다. Novifex는 폴더를 복사해 이 셋을 쓰고, 플러그인의 명령과 에이전트는 쓰지 않습니다. 훅은 Claude Code의 규격을 따릅니다.',
    add: '폴더에서 추가',
    empty: '아직 플러그인이 없습니다',
    emptyText: '이 컴퓨터에 있는 플러그인 폴더를 고르세요. 안에 .claude-plugin이나 .novifex-plugin 폴더가 있습니다. 무엇이 들어 있는지 보고 켜기 전에는 꺼져 있습니다.',
    nothing: '맞는 것이 없습니다',
    nothingText: '이름이나 설명에 이 낱말이 있는 플러그인이 없습니다.',
    cannot: '이 폴더는 추가하지 못했습니다',
    off: '꺼짐',
    broken: '문제 있음',
    wait: '훅 허락 필요',
    brings: '스킬 {skills}개, MCP 서버 {mcp}개, 훅 {hooks}개',
    from: '{source}에서 복사함',
    details: '들어 있는 것',
    remove: '지우기',
    removeTitle: '{name} 플러그인을 지울까요?',
    removeText: 'Novifex 안의 복사본과 켜고 끈 기록이 사라집니다. 원래 폴더는 그대로 있습니다.',
    cancel: '취소',
  },
})
const busy = ref(false)
const refused = ref('')
const looking = ref('')
const removing = ref('')
const details = computed(() => props.all.plugins.find((plugin) => plugin.name === looking.value))

async function add() {
  const path = await pickFolder()
  if (!path) return
  busy.value = true
  refused.value = ''
  try {
    const name = await ask('extend', 'add_plugin', { path })
    emit('changed')
    looking.value = name
  } catch (error) {
    refused.value = error.message
  }
  busy.value = false
}

async function remove() {
  const name = removing.value
  removing.value = ''
  await attempt(() => ask('extend', 'remove_plugin', { name }))
  emit('changed')
}

function turn(on) {
  emit('turn', 'plugin', looking.value, on)
  looking.value = ''
}
</script>

<template>
  <div class="plugins">
    <template v-if="all.plugins.length">
      <p class="muted intro">{{ t('intro') }}</p>
      <div><Button :icon="FolderPlus" :busy="busy" @click="add">{{ t('add') }}</Button></div>
    </template>
    <Banner v-if="refused" tone="danger" :text="`${t('cannot')}. ${refused}`" />
    <Empty v-if="!all.plugins.length" :icon="Blocks" :title="t('empty')" :text="t('emptyText')"><Button :icon="FolderPlus" :busy="busy" @click="add">{{ t('add') }}</Button></Empty>
    <Empty v-else-if="searching && !plugins.length" :icon="Blocks" :title="t('nothing')" :text="t('nothingText')" />
    <ul v-else>
      <Item v-for="plugin in plugins" :key="plugin.name">
        <template #title>
          <h3>{{ plugin.name }}</h3>
          <span v-if="plugin.version" class="muted caption numbers">{{ plugin.version }}</span>
          <Badge v-if="!plugin.on">{{ t('off') }}</Badge>
          <Badge v-if="plugin.hooks_wait" tone="warning">{{ t('wait') }}</Badge>
          <Badge v-if="plugin.problem" tone="warning">{{ t('broken') }}</Badge>
        </template>
        <p v-if="plugin.about">{{ plugin.about }}</p>
        <p v-if="plugin.problem">{{ fromEngine(plugin.problem) }}</p>
        <p class="muted caption">{{ t('brings', { ...plugin, hooks: runs(plugin).length }) }}</p>
        <p v-if="plugin.source" class="muted caption path">{{ t('from', plugin) }}</p>
        <template #controls>
          <Button @click="looking = plugin.name">{{ t('details') }}</Button>
          <Button kind="quiet" @click="removing = plugin.name">{{ t('remove') }}</Button>
        </template>
      </Item>
    </ul>
    <PluginDetails
      v-if="details"
      :plugin="details"
      :skills="all.skills.filter((skill) => skill.from === details.name)"
      :servers="all.mcp.filter((mcp) => mcp.from === details.name)"
      @close="looking = ''"
      @turn="turn"
      @hooks="(on) => emit('turn', 'hooks', looking, on)"
    />
    <Dialog v-if="removing" :title="t('removeTitle', { name: removing })" @close="removing = ''">
      <p>{{ t('removeText') }}</p>
      <template #actions>
        <Button @click="removing = ''">{{ t('cancel') }}</Button>
        <Button kind="danger" @click="remove">{{ t('remove') }}</Button>
      </template>
    </Dialog>
  </div>
</template>

<style scoped>
.plugins {
  display: grid;
  gap: var(--space-16);
}

.intro {
  max-width: calc(var(--layout-reading) + var(--space-64) * 2);
}

.path {
  overflow-wrap: anywhere;
}

ul {
  padding: 0;
  list-style: none;
}
</style>
