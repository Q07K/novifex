<script>
import { ref } from 'vue'

// Outlives the component, so that a look at another page does not lose a server that is being added.
const adding = ref(false)
</script>

<script setup>
// The saved model servers, the first one being the default, and which model does what.
import { ArrowLeft, Plus } from '../ui/icons.js'
import { computed, nextTick, onMounted, useTemplateRef, watch } from 'vue'
import { state } from '../store.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'
import { toAtOnce } from './check.js'
import { look } from './choices.js'
import Connect from './Connect.vue'
import Group from './Group.vue'
import Roles from './Roles.vue'
import ServerCard from './ServerCard.vue'

const t = words({
  en: {
    title: 'Model servers',
    connected: 'Connected servers',
    connected_text: 'New chats use the first one, unless you choose another model below.',
    add: 'Add a server',
    back: 'Back to the list',
    roles: 'Which model does what',
  },
  ko: {
    title: '모델 서버',
    connected: '연결한 서버',
    connected_text: '새 채팅은 첫 번째 서버를 씁니다. 아래에서 다른 모델을 고르면 그 모델을 씁니다.',
    add: '서버 추가',
    back: '목록으로',
    roles: '일마다 쓸 모델',
  },
})
/** The server that was chosen for new chats below the list, if any. */
const forChats = computed(() => state.settings.values.roles?.chat?.server)
const usesFirst = computed(() => !state.settings.values.servers.some(({ address }) => address === forChats.value))
const addButton = useTemplateRef('addButton')
onMounted(() => look(true))
watch(toAtOnce, (address) => address && (adding.value = false), { immediate: true })

// The place where the person was is gone, so go on from the button that is always there.
async function toButton() {
  adding.value = false
  await nextTick()
  addButton.value?.$el.focus()
}
const removed = () => document.activeElement === document.body && toButton()
</script>

<template>
  <template v-if="adding || !state.settings.values.servers?.length">
    <div v-if="state.settings.values.servers?.length"><Button :icon="ArrowLeft" @click="toButton">{{ t('back') }}</Button></div>
    <Connect class="here" @done="toButton" />
  </template>
  <template v-else>
    <h1>{{ t('title') }}</h1>
    <Group :title="t('connected')" :text="t('connected_text')">
      <template #buttons><Button ref="addButton" class="add" :icon="Plus" @click="adding = true">{{ t('add') }}</Button></template>
      <TransitionGroup tag="ul" name="move" @after-leave="removed">
        <ServerCard v-for="(server, n) in state.settings.values.servers" :key="server.address" :server="server" :first="usesFirst ? n === 0 : server.address === forChats" />
      </TransitionGroup>
    </Group>
    <Group :title="t('roles')"><Roles /></Group>
  </template>
</template>

<style scoped>
.here {
  margin: 0;
  padding: 0;
}

.add {
  margin-inline-start: auto;
}

ul {
  display: grid;
  gap: var(--space-12);
  padding: 0;
  list-style: none;
}

/* A server that becomes the default glides to its new place. */
.move-move {
  transition: transform var(--duration-normal) var(--ease-out);
}
</style>
