<script setup>
// Some rows of a diff. A long diff is cut into several of these, so that a choice redraws only the one it is in.
import { MessageCirclePlus } from '../ui/icons.js'
import Button from '../ui/Button.vue'
import { words } from '../words.js'

defineProps({
  rows: { type: Array, required: true },
  /** The number of the first row in the whole diff. */
  start: { type: Number, required: true },
  /** The chosen rows, as numbers in the whole diff. */
  from: { type: Number, default: -1 },
  to: { type: Number, default: -1 },
  /** { row number: comments } */
  notes: { type: Object, required: true },
})
defineEmits(['comment'])
const KINDS = { '+': 'added', '-': 'removed', '\\': 'end' }
const t = words({ en: { end: 'No newline at the end of the file', comment: 'Comment' }, ko: { end: '파일 끝에 줄바꿈이 없음', comment: '댓글' } })
</script>

<template>
  <div class="part">
    <template v-for="(row, n) in rows" :key="n">
      <div v-if="row.gap" class="gap" aria-hidden="true">⋯</div>
      <div v-else class="line" :class="[KINDS[row.sign], { chosen: start + n >= from && start + n <= to }]" :data-n="start + n">
        <span class="gutter"><span>{{ '+\\'.includes(row.sign) ? '' : row.old }}</span><span>{{ '-\\'.includes(row.sign) ? '' : row.now }}</span></span>
        <span class="sign">{{ row.sign === '\\' ? '' : row.sign }}</span>
        <span v-if="row.sign === '\\'" class="text muted">{{ t('end') }}</span>
        <span v-else-if="row.mark" class="text">{{ row.text.slice(0, row.mark[0]) }}<mark>{{ row.text.slice(...row.mark) }}</mark>{{ row.text.slice(row.mark[1]) }}</span>
        <span v-else class="text">{{ row.text }}</span>
        <Button v-if="start + n === to" class="ask" size="small" :icon="MessageCirclePlus" @click="$emit('comment')">{{ t('comment') }}</Button>
      </div>
      <slot v-for="item in notes[start + n]" :key="item.id" :item="item" />
    </template>
  </div>
</template>

<style scoped>
/* What is not on the screen costs nothing, and its place is kept. */
.part {
  content-visibility: auto;
  contain-intrinsic-size: auto 4000px;
  /* The button of the last line sticks out a little. */
  overflow-clip-margin: var(--space-12);
}

.line {
  position: relative;
  display: grid;
  grid-template-columns: auto var(--space-16) minmax(0, 1fr);
  scroll-margin-block: var(--space-40);
}

.gutter {
  display: grid;
  grid-template-columns: repeat(2, calc(var(--digits) * 1ch + var(--space-12)));
  padding-inline-end: var(--space-8);
  color: var(--color-text-muted);
  text-align: end;
  cursor: pointer;
  user-select: none;
}

.gutter:hover {
  color: var(--color-text);
  text-decoration: underline;
}

.sign {
  user-select: none;
}

.text {
  padding-inline-end: var(--space-16);
  overflow-wrap: anywhere;
  word-break: normal;
  white-space: pre-wrap;
  tab-size: 4;
}

.added {
  background: var(--color-diff-add);
}

.removed {
  background: var(--color-diff-remove);
}

mark {
  border-radius: 2px;
  background: var(--color-diff-add-word);
  color: inherit;
}

.removed mark {
  background: var(--color-diff-remove-word);
}

.chosen .gutter {
  background: var(--color-selected);
  color: var(--color-text);
  font-weight: var(--weight-semibold);
}

.ask {
  position: absolute;
  inset-block-start: -2px;
  inset-inline-end: var(--space-8);
}

.gap {
  height: var(--control-small);
  background: var(--color-surface);
  color: var(--color-text-muted);
  text-align: center;
  user-select: none;
}
</style>
