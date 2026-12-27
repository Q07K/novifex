<script setup>
// Which model does what, for all folders or for one, and where each value comes from.
import { computed, ref, watch } from 'vue'
import { ask } from '../engine.js'
import { labelsOf } from '../projects/labels.js'
import { projectAt } from '../projects/projects.js'
import { attempt, readSettings, state } from '../store.js'
import Badge from '../ui/Badge.vue'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { isOutside } from './address.js'
import Select from '../ui/Select.vue'
import ModelSelect from './ModelSelect.vue'
import { save } from './save.js'

const props = defineProps({ folder: { type: String, default: '' } })
const t = words({
  en: {
    where: 'Applies to',
    all: 'All folders',
    only: 'Only {folder}',
    chat: 'New chats',
    chatHint: 'What a new chat starts with. You can still choose another one there.',
    explore: 'Looking around (/explore)',
    exploreHint: 'A helper that searches files and reports back.',
    review: 'Reviewing (/review)',
    reviewHint: 'A helper that takes a second, critical look.',
    title: 'Naming chats',
    titleHint: 'Gives a new chat its name, once no chat is working.',
    first: 'The first model in your list',
    same: 'Same as the chat',
    from_folder: 'Set for this folder',
    from_person: 'Set for all folders',
    reset: 'Use the setting for all folders',
    slower: 'A helper with another model cannot reuse what the server has already read of the chat.',
    outside: 'This server is outside your network. The code goes there.',
    fixed: 'Side questions and helpers that take over a chat always have the model of that chat.',
    running: 'Work that has started keeps its model.',
  },
  ko: {
    where: '적용할 곳',
    all: '모든 폴더',
    only: '{folder}만',
    chat: '새 채팅',
    chatHint: '새 채팅이 처음에 쓰는 모델입니다. 채팅을 시작할 때 다른 것으로 바꿀 수 있습니다.',
    explore: '찾아보기 (/explore)',
    exploreHint: '파일을 찾아 읽고 보고하는 도우미입니다.',
    review: '검토 (/review)',
    reviewHint: '한 일을 비판적으로 다시 보는 도우미입니다.',
    title: '채팅 이름 짓기',
    titleHint: '새 채팅에 이름을 붙입니다. 일하는 채팅이 없을 때만 합니다.',
    first: '목록의 첫 번째 모델',
    same: '채팅과 같음',
    from_folder: '이 폴더에서 정함',
    from_person: '모든 폴더에서 정함',
    reset: '모든 폴더의 값 쓰기',
    slower: '채팅과 다른 모델을 쓰면, 서버가 이미 읽어 둔 채팅 내용을 다시 쓰지 못해 느려집니다.',
    outside: '내 네트워크 밖의 서버입니다. 코드가 그곳으로 나갑니다.',
    fixed: '곁에서 묻는 질문과 채팅을 이어받은 도우미는 늘 그 채팅의 모델을 씁니다.',
    running: '이미 시작한 일의 모델은 바뀌지 않습니다.',
  },
})
const ROLES = ['chat', 'explore', 'review', 'title']
const folders = computed(() => {
  const main = Object.values(state.cards).filter((card) => card.kind === 'main').sort((a, b) => b.changed - a.changed)
  return [...new Set([props.folder, ...main.map((card) => card.folder)].filter(Boolean))].slice(0, 20)
})
const folder = ref(props.folder)
const shown = ref({ values: {}, from: {} })
const labels = computed(() => labelsOf(folders.value, projectAt))

const load = () => attempt(async () => (shown.value = await ask('settings', 'read', folder.value ? { folder: folder.value } : {})))
// Removing a server also removes it here.
watch([folder, () => state.settings], load, { immediate: true })

const pickOf = (role) => shown.value.values.roles?.[role] ?? { server: '', model: '' }
const fromOf = (role) => (shown.value.from.roles?.[role] === 'folder' ? 'folder' : pickOf(role).model ? 'person' : 'none')

async function choose(role, pick) {
  const done = await save(async () => {
    // Only the values of this layer are written back, not the ones that come from the other.
    const layer = folder.value ? 'folder' : 'person'
    const own = Object.fromEntries(Object.entries(shown.value.values.roles ?? {}).filter(([name]) => shown.value.from.roles?.[name] === layer))
    if (pick) own[role] = pick
    else delete own[role]
    const roles = Object.keys(own).length ? own : null
    shown.value = await ask('settings', 'write', folder.value ? { scope: 'folder', folder: folder.value, values: { roles } } : { scope: 'person', values: { roles } })
    if (!folder.value) await readSettings()
  })
  // The list jumps back.
  if (!done) load()
}
</script>

<template>
  <section class="roles">
    <Field v-if="folders.length" v-slot="{ id }" :label="t('where')">
      <Select :id="id" v-model="folder">
        <option value="">{{ t('all') }}</option>
        <option v-for="path in folders" :key="path" :value="path" :title="path">{{ t('only', { folder: labels[path] }) }}</option>
      </Select>
    </Field>
    <div v-for="role in ROLES" :key="role" class="role">
      <Field v-slot="{ id }" :label="t(role)" :hint="t(`${role}Hint`)">
        <ModelSelect :id="id" :model-value="pickOf(role)" :same="t(role === 'chat' ? 'first' : 'same')" @update:model-value="(pick) => choose(role, pick)" />
      </Field>
      <div v-if="fromOf(role) !== 'none'" class="more">
        <Badge>{{ t(`from_${fromOf(role)}`) }}</Badge>
        <Button v-if="folder && fromOf(role) === 'folder'" kind="quiet" size="small" @click="choose(role, null)">{{ t('reset') }}</Button>
      </div>
      <Banner v-if="isOutside(pickOf(role).server)" tone="warning" :text="t('outside')" />
      <p v-else-if="(role === 'explore' || role === 'review') && pickOf(role).model" class="muted caption">{{ t('slower') }}</p>
    </div>
    <p class="muted caption">{{ t('fixed') }} {{ t('running') }}</p>
  </section>
</template>

<style scoped>
.roles,
.role {
  display: grid;
  gap: var(--space-8);
}

.roles {
  gap: var(--space-20);
}

.more {
  display: flex;
  align-items: center;
  gap: var(--space-8);
}
</style>
