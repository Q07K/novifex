<script setup>
// Things a person brought into a message. In the message box they can be commented on and removed.
import { AppWindow, Columns2, FileDiff, FileText, Layers, MousePointerClick, OctagonX, SquareTerminal, TextQuote, X } from '../ui/icons.js'
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import Button from '../ui/Button.vue'
import Detail from './Detail.vue'
import { isPicture } from './pictures.js'
import Pictures from './Pictures.vue'
import { t } from './texts.js'

const props = defineProps({ pieces: { type: Array, required: true }, change: Boolean })
const emit = defineEmits(['remove'])
const icons = { quote: TextQuote, file: FileText, diff: FileDiff, element: MousePointerClick, layer: Layers, page: AppWindow, error: OctagonX, terminal: SquareTerminal, open: Columns2 }
const open = ref('')
const pictures = computed(() => props.pieces.filter(isPicture))
const others = computed(() => props.pieces.filter((p) => !isPicture(p)))
// The newest is at the end, and the box shows only a few at once.
const all = useTemplateRef('all')
watch(() => props.pieces.length, async (now, before) => {
  if (!props.change || now < before) return
  await nextTick()
  all.value?.scrollTo({ top: all.value.scrollHeight })
})
</script>

<template>
  <div ref="all" class="all" :class="{ change }">
    <Pictures v-if="pictures.length" :pictures="pictures" :change="change" @remove="(id) => emit('remove', id)" />
    <ul v-if="others.length">
      <li v-for="p in others" :key="p.id">
        <div class="line">
          <button type="button" class="row" :aria-expanded="open === p.id" @click="open = open === p.id ? '' : p.id">
            <component :is="icons[p.kind] ?? TextQuote" :size="16" aria-hidden="true" />
            <span class="clip title">{{ p.kind === 'open' ? t('beside') : p.title }}</span>
            <span v-if="p.from" class="clip muted from">{{ p.from }}</span>
          </button>
          <template v-if="change">
            <textarea v-model="p.note" class="input note" rows="1" :aria-label="`${t('note')}: ${p.title}`" :placeholder="t('notePlace')" @keydown.enter.exact.prevent />
            <Button kind="quiet" size="small" :icon="X" :label="`${t('remove')}: ${p.title}`" @click="emit('remove', p.id)" />
          </template>
        </div>
        <Detail v-if="open === p.id" :text="p.text || p.title" />
        <p v-if="!change && p.note" class="said">{{ p.note }}</p>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.all {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
}

/* Only here, because a container does not grow with what is in it, and a message in the chat does. */
.change {
  container-type: inline-size;
}

ul {
  display: grid;
  gap: var(--space-4);
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
  background: var(--color-canvas);
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-4);
  padding: 0 var(--space-4);
}

.row {
  flex: 1 1 40%;
  min-width: 0;
}

.row > svg {
  flex: none;
}

.title {
  flex: none;
  max-width: 60%;
}

.title:last-child {
  flex: 0 1 auto;
  max-width: none;
}

/* Beside a comment there is little room, and the name says more than the place. */
.line:has(.note) .row {
  flex: 0 1 auto;
  max-width: 60%;
}

.line:has(.note) .title {
  flex: 0 1 auto;
  max-width: none;
}

.note {
  flex: 1 1 40%;
  min-width: 0;
  height: auto;
  max-height: 72px;
  padding: var(--space-4) var(--space-8);
  --line: transparent;
  field-sizing: content;
  resize: none;
}

.note:hover {
  --line: var(--color-border-control);
}

/* The words of the person need the whole width there. */
@container (max-width: 480px) {
  .line:has(.note) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    padding-bottom: var(--space-4);
  }

  .line:has(.note) .row {
    max-width: none;
  }

  .note {
    grid-row: 2;
    grid-column: 1 / -1;
  }
}

.said {
  white-space: pre-wrap;
  padding: 0 var(--space-12) var(--space-8);
  overflow-wrap: anywhere;
}
</style>
