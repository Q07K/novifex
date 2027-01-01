<script setup>
// The name, the colour and the icon that a person gives to a project, and what its tabs look like with the first two.
import { Check } from '../ui/icons.js'
import { computed, onMounted, ref, useId, useTemplateRef } from 'vue'
import { layout } from '../layout/layout.js'
import { panes } from '../panes.js'
import { state } from '../store.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import CheckBox from '../ui/Check.vue'
import Dialog from '../ui/Dialog.vue'
import Field from '../ui/Field.vue'
import { words } from '../words.js'
import { COLOURS, dotOf, tint } from './colours.js'
import { nameFrom, samplesOf } from './dialogs.js'
import { ICONS } from './icons.js'
import { changeLook, projectAt } from './projects.js'
import { LONGEST, shownExtras, startFrom } from './rules.js'

const props = defineProps({ folder: { type: String, required: true } })
const emit = defineEmits(['close'])

const t = words({
  en: { title: 'Project settings', name: 'Name', only: 'Only the name in the app changes, not that of the folder.', colour: 'Colour', none: 'No colour', plain: 'None', blue: 'Blue', teal: 'Teal', green: 'Green', yellow: 'Yellow', orange: 'Orange', red: 'Red', pink: 'Pink', purple: 'Purple', icon: 'Icon', folder: 'Folder', code: 'Code', terminal: 'Terminal', globe: 'Web', phone: 'Phone', server: 'Server', database: 'Data', package: 'Package', book: 'Book', flask: 'Experiment', palette: 'Design', wrench: 'Tool', rocket: 'Rocket', cart: 'Shop', work: 'Work', game: 'Game', preview: 'Preview of the tabs', cancel: 'Cancel', save: 'Save', chats: 'New chats', chatsAbout: 'How a new chat in this project begins.', worktree: 'Work in a worktree', worktreeAbout: 'Your files stay as they are until you bring the changes back. Only for Git repositories.', extras: 'Extra tools', extrasAbout: 'More tools make every request longer.', smallModel: 'With a model of small context, browser, terminals and canvas stay off.', helper: 'Sub-agents', browser: 'Browser', panes: 'Terminals and panes', canvas: 'Canvas', design: 'Design', all: 'All chats', suggest: 'Suggest the next message', suggestAbout: 'After a reply, what you may want to say next appears faintly in the message box. Tab puts it in. It takes one more request to the model for each reply.' },
  ko: { title: '프로젝트 설정', name: '이름', only: '앱에 보이는 이름만 바뀌고 폴더 이름은 그대로입니다.', colour: '색', none: '색 없음', plain: '없음', blue: '파랑', teal: '청록', green: '초록', yellow: '노랑', orange: '주황', red: '빨강', pink: '분홍', purple: '보라', icon: '아이콘', folder: '폴더', code: '코드', terminal: '터미널', globe: '웹', phone: '휴대폰', server: '서버', database: '데이터', package: '패키지', book: '책', flask: '실험', palette: '디자인', wrench: '도구', rocket: '로켓', cart: '가게', work: '업무', game: '게임', preview: '탭 미리보기', cancel: '취소', save: '저장', chats: '새 채팅', chatsAbout: '이 프로젝트의 새 채팅은 이렇게 시작합니다.', worktree: '워크트리에서 작업', worktreeAbout: '내가 가져올 때까지 원래 파일은 그대로 있습니다. Git 저장소에서만 됩니다.', extras: '도구 더하기', extrasAbout: '도구가 많으면 요청이 길어집니다.', smallModel: '컨텍스트가 작은 모델에서는 브라우저, 터미널과 화면, 캔버스를 켜지 않습니다.', helper: '서브에이전트', browser: '브라우저', panes: '터미널과 화면', canvas: '캔버스', design: '디자인', all: '모든 채팅', suggest: '다음 메시지 제안', suggestAbout: '답이 끝나면 다음에 할 만한 말이 입력칸에 흐리게 뜹니다. Tab을 누르면 입력칸에 들어갑니다. 답마다 모델에 요청을 한 번 더 보냅니다.' },
})

const project = projectAt(props.folder)
const name = ref(project.name)
const colour = ref(Object.hasOwn(COLOURS, project.colour) ? project.colour : '')
// A folder is what every project has, so it is not written down.
const icon = ref(Object.hasOwn(ICONS, project.icon) && project.icon !== 'folder' ? project.icon : '')
const samples = computed(() => samplesOf(project.folder, layout.tabs, state.cards, layout.active).map((at) => ({ icon: panes[at.pane].iconOf?.(at) ?? panes[at.pane].icon, title: panes[at.pane].title(at) })))
const group = useId()
const iconGroup = useId()
const input = useTemplateRef('input')
onMounted(() => input.value.select())

// How new chats begin.
const worktree = ref(Boolean(project.start.worktree))
const extras = ref(shownExtras(project.start))
// How all of them go on.
const suggest = ref(project.suggest)

const busy = ref(false)
const problem = ref('')
async function save() {
  if (busy.value) return
  busy.value = true
  try {
    await changeLook(project.folder, { name: nameFrom(name.value, project), colour: colour.value, icon: icon.value, start: startFrom(worktree.value, extras.value), suggest: suggest.value })
    emit('close')
  } catch (error) {
    // What was chosen is still here for another try.
    problem.value = error.message
    busy.value = false
  }
}
</script>

<template>
  <Dialog wide :title="t('title')" @close="emit('close')">
    <div class="parts" @keydown.enter="$event.isComposing || save()">
      <div class="half">
      <Field v-slot="{ id, described }" :label="t('name')" :hint="t('only')">
        <input :id="id" ref="input" v-model="name" class="input" type="text" :maxlength="LONGEST" :placeholder="project.short" :aria-describedby="described" autocomplete="off" spellcheck="false" />
      </Field>
      <div class="colours">
        <p><span :id="group" class="label">{{ t('colour') }}</span><span class="muted" aria-hidden="true">{{ t(colour || 'plain') }}</span></p>
        <div class="palette" role="radiogroup" :aria-labelledby="group">
          <label v-for="one in ['', ...Object.keys(COLOURS)]" :key="one" class="swatch" :class="{ none: !one }" :style="one && dotOf(one)" :title="t(one || 'none')">
            <input v-model="colour" class="unseen" type="radio" :name="group" :value="one" :aria-label="t(one || 'none')" />
            <Check v-if="one === colour" :size="16" aria-hidden="true" />
            <svg v-else-if="!one" viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path d="M4 20 20 4" /></svg>
          </label>
        </div>
      </div>
      <div class="colours">
        <p><span :id="iconGroup" class="label">{{ t('icon') }}</span><span class="muted" aria-hidden="true">{{ t(icon || 'folder') }}</span></p>
        <div class="palette shapes" role="radiogroup" :aria-labelledby="iconGroup">
          <label v-for="(shape, one) in ICONS" :key="one" class="swatch shape" :title="t(one)">
            <input v-model="icon" class="unseen" type="radio" :name="iconGroup" :value="one === 'folder' ? '' : one" :aria-label="t(one)" />
            <component :is="shape" :size="16" aria-hidden="true" />
          </label>
        </div>
      </div>
      <div class="preview" aria-hidden="true">
        <p class="label">{{ t('preview') }}</p>
        <div class="window" :style="tint(colour)">
          <div class="tabs">
            <div v-for="({ icon, title }, n) in samples" :key="n" class="tab" :class="{ shown: !n }">
              <component :is="icon" :size="16" />
              <span class="of">{{ name.trim() || project.short }}</span><span class="slash"> / </span><span class="clip">{{ title }}</span>
            </div>
          </div>
        </div>
      </div>
      </div>
      <div class="half chats">
        <div>
          <p class="label">{{ t('chats') }}</p>
          <p class="caption muted">{{ t('chatsAbout') }}</p>
        </div>
        <div>
          <CheckBox v-model="worktree">{{ t('worktree') }}</CheckBox>
          <p class="caption muted under">{{ t('worktreeAbout') }}</p>
        </div>
        <div class="tools">
          <p class="label">{{ t('extras') }}</p>
          <p class="caption muted" :title="t('smallModel')">{{ t('extrasAbout') }}</p>
          <CheckBox v-for="(on, one) in extras" :key="one" v-model="extras[one]">{{ t(one) }}</CheckBox>
        </div>
        <div class="tools">
          <p class="label">{{ t('all') }}</p>
          <div>
            <CheckBox v-model="suggest">{{ t('suggest') }}</CheckBox>
            <p class="caption muted under">{{ t('suggestAbout') }}</p>
          </div>
        </div>
      </div>
      <Banner v-if="problem" class="problem" tone="danger" :text="problem" />
    </div>
    <template #actions>
      <Button @click="emit('close')">{{ t('cancel') }}</Button>
      <Button kind="primary" :busy="busy" @click="save">{{ t('save') }}</Button>
    </template>
  </Dialog>
</template>

<style scoped>
.parts {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: var(--space-24);
  min-width: 0;
}

.half {
  display: grid;
  gap: var(--space-16);
  align-content: start;
  min-width: 0;
}

.tools {
  display: grid;
  gap: var(--space-8);
}

.under {
  padding-inline-start: var(--space-24);
}

.problem {
  grid-column: 1 / -1;
}

@media (width < 720px) {
  .parts {
    grid-template-columns: minmax(0, 1fr);
  }
}

.label {
  font-weight: var(--weight-medium);
}

.colours {
  display: grid;
  gap: var(--space-8);
}

.colours > p,
.palette {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}

.swatch {
  position: relative;
  display: grid;
  place-items: center;
  width: var(--control-medium);
  height: var(--control-medium);
  border: var(--border-thin) solid var(--dot-edge);
  border-radius: var(--radius-8);
  background: var(--dot);
  color: var(--dot-tick);
  forced-color-adjust: none;
}

.none {
  --dot: var(--color-raised);
  --dot-edge: var(--color-border-control);
  --dot-tick: var(--color-text-muted);
}

.shape {
  --dot: var(--color-raised);
  --dot-edge: var(--color-border-control);
  --dot-tick: var(--color-text);
}

/* Two rows of eight. */
.palette.shapes {
  display: grid;
  grid-template-columns: repeat(8, max-content);
}

.none path {
  stroke: currentColor;
  stroke-width: 2;
  stroke-linecap: round;
}

.swatch:has(:checked) {
  box-shadow: 0 0 0 2px var(--color-raised), 0 0 0 4px var(--color-text);
}

/* Around the ring of the chosen one. */
.swatch:has(:focus-visible) {
  outline: var(--border-thick) solid var(--color-focus);
  outline-offset: 5px;
}

.preview {
  display: grid;
  gap: var(--space-4);
  min-width: 0;
}

.window {
  overflow: hidden;
  height: 56px;
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  /* What is left below the row of the tabs. */
  --below: calc(100% - 40px - var(--border-thin));
  /* Below the tabs, the colour of the shown one spreads from it, as in the app. */
  background:
    linear-gradient(transparent 25%, var(--color-canvas)) bottom / 100% var(--below) no-repeat,
    linear-gradient(90deg, var(--tint) 212px, transparent 376px) bottom / 100% var(--below) no-repeat,
    linear-gradient(var(--color-canvas) 0 0) bottom / 100% var(--below) no-repeat,
    var(--color-surface);
}

/* The sizes are those of the row of tabs. */
.tabs {
  display: flex;
  gap: var(--space-6);
  height: calc(40px + var(--border-thin));
  padding: var(--space-6) var(--space-12) 0;
  box-shadow: inset 0 calc(-1 * var(--border-thin)) 0 var(--color-border);
}

.tab {
  position: relative;
  isolation: isolate;
  display: flex;
  flex: 1 1 0;
  align-items: center;
  min-width: 0;
  height: 28px;
  padding: 0 var(--space-8);
  color: var(--color-text-muted);
  white-space: pre;
}

.tab > svg {
  flex: none;
  margin-inline-end: var(--space-8);
}

.tab > :is(svg, .of, .slash) {
  flex: none;
  color: var(--tint-ink);
}

.of {
  max-width: max(40%, 40px);
  overflow: hidden;
  text-overflow: ellipsis;
}

.tab::before {
  content: '';
  position: absolute;
  inset: 0;
  z-index: -1;
  border-radius: var(--radius-8);
  background: var(--tint);
}

/* It is one with the bar below, so it widens where the two meet. */
.shown {
  color: var(--color-text);
}

.shown::before {
  inset-block-end: 7px;
  border: var(--border-thin) solid var(--color-border);
  border-bottom: 0;
  border-radius: var(--radius-8) var(--radius-8) 0 0;
}

.shown::after {
  --curve: transparent 13.75px, var(--color-border) 14.25px 14.75px, var(--tint) 15.25px;
  content: '';
  position: absolute;
  inset: auto -12px -8px;
  z-index: -1;
  height: 16px;
  background:
    radial-gradient(circle at -2px 0, var(--curve)) left / 13px 100% no-repeat,
    radial-gradient(circle at calc(100% + 2px) 0, var(--curve)) right / 13px 100% no-repeat,
    linear-gradient(var(--tint) 0 0) center / calc(100% - 24px) 100% no-repeat;
}
</style>
