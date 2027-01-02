<script setup>
// The hooks of a plugin: when each one runs and what it starts, and those that never run here.
import { computed } from 'vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Check from '../ui/Check.vue'
import { words } from '../words.js'
import { grouped } from './hooks.js'

const props = defineProps({ plugin: { type: Object, required: true } })
/** Whether the person wants the hooks. A yes counts for the hooks as they are now. */
const emit = defineEmits(['turn'])
const t = words({
  en: {
    title: 'Hooks',
    what: 'Hooks are programs that run by themselves at set times. They run with your rights, also in chats that can only look.',
    reads: 'A hook can read the whole chat it runs in.',
    wakes: 'It can wake a resting chat and make the model work again.',
    changed: 'The hooks of this plugin have changed, so they do not run now. Look at them and allow them again.',
    allow: 'Allow again',
    stop: 'Turn the hooks off',
    use: 'Use the hooks',
    only: 'Only for {matcher}',
    SessionStart: 'When a chat begins or goes on',
    UserPromptSubmit: 'Before the model gets a message',
    UserPromptExpansion: 'When a message starts with a skill',
    PreToolUse: 'Before a tool runs',
    PermissionRequest: 'When you are asked for permission',
    PostToolUse: 'After a tool has run',
    PostToolUseFailure: 'After a tool has failed',
    SubagentStart: 'When a subagent begins',
    Stop: 'When the model has finished',
    StopFailure: 'When the work has failed',
    unused: 'Hooks that Novifex does not run',
    event: 'They wait for something that does not happen in Novifex.',
    kind: 'They are no programs to start, but a prompt or a web address, for example.',
    matcher: 'The condition for when they run (matcher) cannot be read.',
    if: 'They have a condition about a tool (if), but run at a time without one.',
    modules: 'They run only inside of Claude Code.',
    skill: 'They stand at the top of the file of a skill.',
  },
  ko: {
    title: '훅',
    what: '훅은 정해진 때에 저절로 도는 프로그램입니다. 내 권한으로 돌고, 보기만 하는 채팅에서도 돕니다.',
    reads: '훅은 그 채팅의 대화 전체를 읽을 수 있습니다.',
    wakes: '쉬는 채팅을 깨워 모델에게 다시 일을 시킬 수 있습니다.',
    changed: '플러그인의 훅이 바뀌어 지금은 돌지 않습니다. 다시 보고 허락하세요.',
    allow: '다시 허락',
    stop: '훅 끄기',
    use: '훅 쓰기',
    only: '{matcher}에만',
    SessionStart: '채팅을 시작하거나 이어 갈 때',
    UserPromptSubmit: '메시지가 모델에 가기 전',
    UserPromptExpansion: '메시지가 스킬 이름으로 시작할 때',
    PreToolUse: '도구를 쓰기 전',
    PermissionRequest: '허락을 물을 때',
    PostToolUse: '도구를 쓴 뒤',
    PostToolUseFailure: '도구가 실패한 뒤',
    SubagentStart: '서브에이전트가 시작할 때',
    Stop: '모델이 일을 마쳤을 때',
    StopFailure: '일이 실패했을 때',
    unused: 'Novifex가 돌리지 않는 훅',
    event: 'Novifex에서는 일어나지 않는 일을 기다립니다.',
    kind: '실행할 프로그램이 아니라 프롬프트나 웹 주소 같은 것입니다.',
    matcher: '언제 돌지 정한 조건(matcher)을 읽을 수 없습니다.',
    if: '도구에 거는 조건(if)이 있는데, 도구와 상관없는 때에 돌게 되어 있습니다.',
    modules: 'Claude Code 안에서만 돕니다.',
    skill: '스킬 파일의 맨 위에 적혀 있습니다.',
  },
})
const groups = computed(() => grouped(props.plugin.hooks))
</script>

<template>
  <section v-if="groups.used.length">
    <h2>{{ t('title') }}</h2>
    <p>{{ t('what') }} {{ t('reads') }}</p>
    <template v-if="plugin.on">
      <Banner v-if="plugin.hooks_wait" tone="warning" :text="t('changed')">
        <Button @click="emit('turn', false)">{{ t('stop') }}</Button>
        <Button @click="emit('turn', true)">{{ t('allow') }}</Button>
      </Banner>
      <Check v-else :model-value="plugin.hooks_on" @update:model-value="(on) => emit('turn', on)">{{ t('use') }}</Check>
    </template>
    <div v-for="[on, hooks] in groups.used" :key="on" class="time">
      <h3>{{ t(on) }} <code class="muted">{{ on }}</code></h3>
      <div v-for="(hook, n) in hooks" :key="n" class="one">
        <p v-if="hook.matcher && hook.matcher !== '*'" class="muted only">{{ t('only', hook) }}</p>
        <pre tabindex="0">{{ hook.command }}</pre>
        <p v-if="hook.wakes" class="muted">{{ t('wakes') }}</p>
      </div>
    </div>
  </section>
  <section v-if="groups.unused.length">
    <h2>{{ t('unused') }}</h2>
    <div v-for="[why, hooks] in groups.unused" :key="why" class="one">
      <p class="muted">{{ t(why) }}</p>
      <ul>
        <li v-for="(hook, n) in hooks" :key="n"><code>{{ [hook.on, hook.command].filter(Boolean).join(': ') }}</code></li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
section,
.time {
  display: grid;
  gap: var(--space-12);
}

.time {
  gap: var(--space-8);
}

.one {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

code,
.only {
  overflow-wrap: anywhere;
}

h3 code {
  font-weight: var(--weight-regular);
}

ul {
  padding: 0;
  list-style: none;
}

pre {
  max-height: 240px;
  padding: var(--space-8) var(--space-12);
  overflow: auto;
  border-radius: var(--radius-8);
  background: var(--color-inset);
  overflow-wrap: anywhere;
  white-space: pre-wrap;
}
</style>
