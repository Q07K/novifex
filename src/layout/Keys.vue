<script setup>
// The page that lists the keys. The names and the keys are those of keys.js.
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { words } from '../words.js'
import { keys } from './keys.js'
import { layout } from './layout.js'

const t = words({
  en: { title: 'Keyboard shortcuts', close: 'Close', window: 'Window', list: 'In the list of chats', tabs: 'On a tab', to: 'to', new: 'New chat', switch: 'Go to a chat, a project or a page', side: 'Show or hide the list', aside: 'Ask on the side', terminal: 'Terminal, and back to the chat', close_: 'Close the tab', reopen: 'Open the last closed tab', next: 'Next tab', previous: 'Previous tab', number: 'A tab by its number, 9 is the last', pane: 'Next pane', paneBack: 'Previous pane', right: 'Split to the right', down: 'Split downwards', move: 'Move the tab to the left', moveBack: 'Move the tab to the right', keys: 'This page', walk: 'Go up and down', fold: 'Fold and unfold', arrange: 'Move a project up or down', open: 'Open', beside: 'Open to the side', rename: 'Rename', remove: 'Remove', others: 'Go to the other tabs', range: 'Choose all up to this one', more: 'Choose one more or one less', only: 'Choose only the shown one again', shut: 'Close', click: 'click', size: 'Resize, when the line between panes has the focus' },
  ko: { title: '단축키', close: '닫기', window: '창', list: '채팅 목록에서', tabs: '탭에서', to: '~', new: '새 채팅', switch: '채팅, 프로젝트, 화면으로 바로 가기', side: '목록 보이기, 숨기기', aside: '곁에서 묻기', terminal: '터미널, 다시 누르면 채팅으로', close_: '탭 닫기', reopen: '마지막에 닫은 탭 열기', next: '다음 탭', previous: '이전 탭', number: '번호로 탭 고르기, 9는 마지막 탭', pane: '다음 칸', paneBack: '이전 칸', right: '오른쪽으로 나누기', down: '아래로 나누기', move: '탭을 왼쪽으로 옮기기', moveBack: '탭을 오른쪽으로 옮기기', keys: '이 화면', walk: '위아래로 움직이기', fold: '접기, 펼치기', arrange: '프로젝트를 위아래로 옮기기', open: '열기', beside: '옆에 열기', rename: '이름 바꾸기', remove: '지우기', others: '다른 탭으로 가기', range: '여기까지 모두 고르기', more: '하나 더 고르거나 빼기', only: '보이는 탭만 고르기', shut: '닫기', click: '클릭', size: '칸 사이의 선을 골랐을 때 크기 바꾸기' },
})
const groups = [
  { title: 'window', rows: [...keys.map(({ name, keys }) => [name === 'close' ? 'close_' : name, keys]), ['size', ['←', '→']]] },
  { title: 'list', rows: [['walk', ['↑', '↓']], ['fold', ['←', '→']], ['arrange', ['Alt+↑', 'Alt+↓']], ['open', ['Enter']], ['beside', ['Ctrl+Enter']], ['rename', ['F2']], ['remove', ['Delete']]] },
  { title: 'tabs', rows: [['others', ['←', '→']], ['open', ['Enter']], ['range', ['Shift+Enter', `Shift+${t('click')}`]], ['more', ['Ctrl+Enter', `Ctrl+${t('click')}`]], ['only', ['Esc']], ['shut', ['Delete']]] },
]
</script>

<template>
  <Dialog wide :title="t('title')" @close="layout.dialog = null">
    <!-- With a place for the keyboard, it scrolls with the arrows in every engine. -->
    <div class="page" tabindex="0"><div class="groups">
      <section v-for="group in groups" :key="group.title">
        <h2>{{ t(group.title) }}</h2>
        <dl>
          <div v-for="[name, all] in group.rows" :key="name">
            <dt>{{ t(name) }}</dt>
            <dd><template v-for="(key, n) in all" :key="key"><span v-if="n && name === 'number'" class="muted">{{ t('to') }}</span><kbd>{{ key }}</kbd></template></dd>
          </div>
        </dl>
      </section>
    </div></div>
    <template #actions><Button @click="layout.dialog = null">{{ t('close') }}</Button></template>
  </Dialog>
</template>

<style scoped>
.page {
  max-height: calc(100vh - 240px);
  padding: var(--space-4);
  overflow: auto;
}

.groups {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(320px, 100%), 1fr));
  align-items: start;
  gap: var(--space-16) var(--space-32);
}

/* The keys of the window are as many as the others together. */
section:first-child {
  grid-row: span 2;
}

dl {
  margin: var(--space-4) 0 0;
}

dl > div {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-16);
  min-height: var(--control-medium);
  box-shadow: inset 0 calc(-1 * var(--border-thin)) 0 var(--color-border);
}

@media (forced-colors: active) {
  dl > div {
    border-bottom: var(--border-thin) solid;
  }
}

dd {
  display: flex;
  flex: none;
  gap: var(--space-4);
  margin: 0;
}

kbd {
  padding: 0 var(--space-4);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-4);
  background: var(--color-inset);
  font: var(--text-caption);
  line-height: 20px;
}
</style>
