<script setup>
// Everything a plugin brings, before it is turned on: its skills, the programs it starts, its hooks, and what is not used.
import { fromEngine } from '../engine-words.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { words } from '../words.js'
import { runs, usable } from './hooks.js'
import PluginHooks from './PluginHooks.vue'
import ServerCommand from './ServerCommand.vue'

defineProps({
  plugin: { type: Object, required: true },
  skills: { type: Array, required: true },
  servers: { type: Array, required: true },
})
/** "turn" is about the plugin and "hooks" only about its hooks. */
const emit = defineEmits(['close', 'turn', 'hooks'])
const t = words({
  en: {
    title: 'What {name} brings',
    skills: 'Skills',
    servers: 'MCP servers',
    nothing: 'It brings nothing that Novifex can use.',
    left: 'Not used by Novifex: {what}.',
    commands: 'commands',
    agents: 'agents',
    lsp: 'language servers',
    styles: 'output styles',
    warning: 'Once it is on, the programs below can run with your rights. They can read and change your files and use the network. Turn it on only if you trust where it comes from.',
    text: 'The model follows the text of a skill that you use. Turn the plugin on only if you trust where it comes from.',
    keep: 'Keep it off',
    turnOn: 'Turn it on',
    turnOff: 'Turn it off',
    close: 'Close',
  },
  ko: {
    title: '{name}에 들어 있는 것',
    skills: '스킬',
    servers: 'MCP 서버',
    nothing: 'Novifex가 쓸 수 있는 것이 없습니다.',
    left: 'Novifex가 쓰지 않는 것: {what}.',
    commands: '명령',
    agents: '에이전트',
    lsp: '언어 서버',
    styles: '출력 스타일',
    warning: '켜면 아래 프로그램이 내 권한으로 돌 수 있습니다. 내 파일을 읽고 고치거나 네트워크를 쓸 수 있으니, 믿을 수 있는 곳에서 받았을 때만 켜세요.',
    text: '스킬을 쓰면 모델이 그 글을 따릅니다. 믿을 수 있는 곳에서 받았을 때만 켜세요.',
    keep: '꺼 두기',
    turnOn: '켜기',
    turnOff: '끄기',
    close: '닫기',
  },
})
</script>

<template>
  <Dialog wide :title="t('title', plugin)" @close="emit('close')">
    <p v-if="plugin.about">{{ plugin.about }}</p>
    <Banner v-if="plugin.problem" tone="danger" :text="fromEngine(plugin.problem)" />
    <Banner v-if="!plugin.on && usable(plugin, servers, skills)" tone="warning" :text="t(servers.length || runs(plugin).length ? 'warning' : 'text')" />
    <p v-if="!usable(plugin, servers, skills)" class="muted">{{ t('nothing') }}</p>
    <section v-if="servers.length">
      <h2>{{ t('servers') }}</h2>
      <div v-for="{ server, problem } in servers" :key="server.name" class="one">
        <h3>{{ server.name }}</h3>
        <ServerCommand :server="server" />
        <p v-if="problem" class="muted">{{ fromEngine(problem) }}</p>
      </div>
    </section>
    <PluginHooks v-if="plugin.hooks?.length" :plugin="plugin" @turn="(on) => emit('hooks', on)" />
    <section v-if="skills.length">
      <h2>{{ t('skills') }}</h2>
      <div v-for="skill in skills" :key="skill.path" class="one">
        <code>/{{ skill.name }}</code>
        <p class="muted">{{ skill.about || fromEngine(skill.problem) }}</p>
      </div>
    </section>
    <p v-if="plugin.left_out" class="muted">{{ t('left', { what: plugin.left_out.map((part) => t(part)).join(', ') }) }}</p>
    <template #actions>
      <template v-if="plugin.on">
        <Button @click="emit('turn', false)">{{ t('turnOff') }}</Button>
        <Button @click="emit('close')">{{ t('close') }}</Button>
      </template>
      <template v-else>
        <Button @click="emit('close')">{{ t('keep') }}</Button>
        <Button v-if="usable(plugin, servers, skills)" kind="primary" @click="emit('turn', true)">{{ t('turnOn') }}</Button>
      </template>
    </template>
  </Dialog>
</template>

<style scoped>
section {
  display: grid;
  gap: var(--space-12);
}

.one {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

code {
  overflow-wrap: anywhere;
}
</style>
