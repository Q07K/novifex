<script setup>
// Some models next to each other, task by task.
import { computed } from 'vue'
import { words } from '../words.js'
import EvaluateBar from './EvaluateBar.vue'
import { sideBySide } from './evaluate-results.js'
import { duration, place, taskTitle } from './evaluate-words.js'
import { tests } from './evaluate.js'

/** Entries of `models` in evaluate-results.js. */
const props = defineProps({ groups: { type: Array, required: true } })
const t = words({
  en: {
    task: 'Task',
    total: 'All together',
    totalSome: 'The {n} tasks that all have done',
    totalNone: 'These models have no task in common yet, so there is nothing to add up.',
    one: '1 run, {time}',
    runs: '{n} runs, {time} each',
    none: 'not tested',
  },
  ko: {
    task: '과제',
    total: '모두 합쳐',
    totalSome: '모두가 해 본 과제 {n}개',
    totalNone: '이 모델들이 함께 해 본 과제가 아직 없어서 합칠 수 없습니다.',
    one: '1번, {time}',
    runs: '{n}번, 한 번에 {time}',
    none: '해 보지 않음',
  },
})
const both = computed(() => sideBySide(props.groups))
const tasks = computed(() => tests.tasks.map((task) => task.id).filter((id) => props.groups.some((g) => g.tasks[id])))
</script>

<template>
  <div class="scroll" tabindex="0" role="group" :aria-label="t('task')">
    <table>
      <thead>
        <tr>
          <th scope="col">{{ t('task') }}</th>
          <th v-for="group in groups" :key="group.key" scope="col">
            <span class="clip name" :title="group.model">{{ group.model }}</span>
            <span class="clip muted caption">{{ place(group) }}</span>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="id in tasks" :key="id">
          <th scope="row">{{ taskTitle(id, tests.tasks) }}</th>
          <td v-for="group in groups" :key="group.key" :data-label="group.model">
            <template v-if="group.tasks[id]">
              <EvaluateBar :points="group.tasks[id].points" />
              <span class="muted caption numbers">{{ t(group.tasks[id].runs === 1 ? 'one' : 'runs', { n: group.tasks[id].runs, time: duration(group.tasks[id].seconds) }) }}</span>
            </template>
            <span v-else class="muted">{{ t('none') }}</span>
          </td>
        </tr>
      </tbody>
      <tfoot v-if="both.common.length">
        <tr>
          <th scope="row">{{ both.common.length === tasks.length ? t('total') : t('totalSome', { n: both.common.length }) }}</th>
          <td v-for="(group, n) in groups" :key="group.key" :data-label="group.model"><EvaluateBar :points="both.points[n]" strong /></td>
        </tr>
      </tfoot>
    </table>
  </div>
  <p v-if="!both.common.length" class="muted">{{ t('totalNone') }}</p>
</template>

<style scoped>
.scroll {
  overflow-x: auto;
}

table {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

th,
td {
  width: 176px;
  padding: var(--space-8);
  text-align: start;
  vertical-align: top;
}

thead th {
  vertical-align: bottom;
}

thead span {
  display: block;
}

.name {
  font-weight: var(--weight-medium);
}

th {
  font-weight: var(--weight-regular);
}

tbody tr,
tfoot tr {
  border-top: var(--border-thin) solid var(--color-border);
}

tfoot th {
  font-weight: var(--weight-medium);
}

/* Too narrow for columns: under each task, one line for each model. */
@container (width < 600px) {
  table,
  tbody,
  tfoot,
  tr,
  tbody th,
  tfoot th,
  td {
    display: block;
    width: auto;
  }

  thead {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  tbody tr,
  tfoot tr {
    padding: var(--space-4) 0;
  }

  td {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(0, 3fr);
    column-gap: var(--space-8);
    padding-block: var(--space-4);
  }

  td::before {
    overflow: hidden;
    color: var(--color-text-muted);
    content: attr(data-label);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  td > :nth-child(2) {
    grid-column: 2;
  }
}
</style>
