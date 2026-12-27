<script setup>
// The task list of the model: one line with the current task, which opens to the whole list.
import { ChevronRight, CircleCheck, CircleDashed, CircleSlash, ListTodo } from '../ui/icons.js'
import { computed, ref } from 'vue'
import { t } from './texts.js'

const props = defineProps({ todo: { type: Array, required: true }, expanded: Boolean })
const open = ref(props.expanded)
const icons = { open: CircleDashed, done: CircleCheck, dropped: CircleSlash }
const current = computed(() => props.todo.find((task) => task.state === 'open')?.text ?? '')
const done = computed(() => props.todo.filter((task) => task.state !== 'open').length)
</script>

<template>
  <div class="tasks">
    <button type="button" class="row" :aria-expanded="open" @click="open = !open">
      <ListTodo :size="16" aria-hidden="true" />
      <span class="numbers count">{{ t('todoDone', { done, all: todo.length }) }}</span>
      <span class="clip muted">{{ open ? '' : current }}</span>
      <ChevronRight class="chevron" :class="{ open }" :size="16" aria-hidden="true" />
    </button>
    <ol v-if="open">
      <li v-for="(task, n) in todo" :key="n" :class="task.state">
        <component :is="icons[task.state] ?? CircleDashed" :size="16" aria-hidden="true" />
        <span>{{ task.text }}<span v-if="task.state !== 'open'" class="unseen"> ({{ t(task.state) }})</span></span>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.tasks {
  min-width: 0;
}

.row > svg,
.count {
  flex: none;
}

.chevron {
  margin-inline-start: auto;
  color: var(--color-text-muted);
  transition: rotate var(--duration-fast) var(--ease-out);
}

.open.chevron {
  rotate: 90deg;
}

ol {
  display: grid;
  gap: var(--space-4);
  max-height: 200px;
  padding: var(--space-4) var(--space-8) var(--space-8);
  overflow: auto;
  list-style: none;
}

li {
  display: flex;
  gap: var(--space-8);
  overflow-wrap: anywhere;
}

li > svg {
  flex: none;
  margin-block: 2px;
}

.done,
.dropped {
  color: var(--color-text-muted);
}

.done > svg {
  color: var(--color-success);
}

.dropped > span {
  text-decoration: line-through;
}
</style>
