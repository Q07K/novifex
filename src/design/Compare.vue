<script setup>
// Two versions: the pages next to each other at the same size and in the same theme, or the lines that differ.
import { ArrowRight } from '../ui/icons.js'
import { computed, reactive, ref, shallowRef, watch } from 'vue'
import Pick from '../chat/Pick.vue'
import { ask } from '../engine.js'
import Lines from '../review/Lines.vue'
import { rowsOf } from '../review/rows.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import { canShow, toPage } from './page.js'
import Stage from './Stage.vue'
import { t } from './texts.js'
import { versionsOf } from './versions.js'
import { view } from './view.js'

const props = defineProps({ chat: { type: String, required: true }, name: { type: String, required: true }, kind: { type: String, required: true }, history: { type: Array, required: true } })
const emit = defineEmits(['close'])

const SIDES = ['left', 'right']
const newest = props.history.at(-1).version
const chosen = reactive([String(props.history.at(-2)?.version ?? newest), String(newest)])
const versions = computed(() => versionsOf(props.history))
const tab = ref(canShow(props.kind) ? 'preview' : 'source')
/** Two pages {page, title}, or the rows of the difference. */
const pages = shallowRef(null)
const rows = shallowRef(null)
const error = ref('')

const pageOf = async (version) => {
  const { card, text } = await ask('design', 'artifact', { chat: props.chat, name: props.name, version })
  return { page: await toPage(card.kind, text), title: `${card.title}, ${t('version', { n: version })}` }
}
let turn = 0
watch([chosen, tab], async () => {
  const now = ++turn
  const [left, right] = chosen.map(Number)
  try {
    const isPages = tab.value === 'preview'
    const found = isPages ? await Promise.all([left, right].map(pageOf)) : rowsOf({ hunks: await ask('design', 'compare', { chat: props.chat, name: props.name, left, right }) })
    if (now !== turn) return
    if (isPages) pages.value = found
    else rows.value = found
    error.value = ''
  } catch (failed) {
    if (now === turn) error.value = failed.message
  }
}, { immediate: true })
const digits = computed(() => String(rows.value?.at(-1)?.now ?? 1).length)
</script>

<template>
  <div class="compare">
    <header>
      <template v-for="(side, n) in SIDES" :key="side">
        <ArrowRight v-if="n" :size="16" aria-hidden="true" />
        <Pick v-model="chosen[n]" edge :label="t(side)" :options="versions" />
      </template>
      <div v-if="canShow(kind)" class="tabs" role="group" :aria-label="t('compare')">
        <Button v-for="one in ['preview', 'source']" :key="one" kind="quiet" :aria-pressed="tab === one" @click="tab = one">{{ t(one) }}</Button>
      </div>
      <Button @click="emit('close')">{{ t('endCompare') }}</Button>
    </header>
    <div v-if="error" class="wait"><Banner tone="danger" :text="error" /></div>
    <p v-else-if="!(tab === 'preview' ? pages : rows)" class="muted wait" role="status">{{ t('loading') }}</p>
    <div v-else-if="tab === 'preview'" class="pages">
      <Stage v-for="(one, n) in pages" :key="n" :page="one.page" :title="one.title" :dark="view.dark" :width="view.width" />
    </div>
    <p v-else-if="!rows.length" class="muted wait">{{ t('noDifference') }}</p>
    <div v-else class="lines" tabindex="0" role="group" :aria-label="t('source')" :style="{ '--digits': Math.max(digits, 2) }"><Lines :rows="rows" :start="0" :notes="{}" /></div>
  </div>
</template>

<style scoped>
.compare {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  height: 100%;
}

header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  padding: var(--space-8) var(--space-12);
  border-bottom: var(--border-thin) solid var(--color-border);
}

.tabs {
  display: flex;
  gap: var(--space-4);
  margin-inline-start: auto;
}

.tabs [aria-pressed='true'] {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}

.pages {
  display: grid;
  grid-auto-columns: minmax(0, 1fr);
  grid-auto-flow: column;
  min-height: 0;
}

.pages > * + * {
  border-inline-start: var(--border-thin) solid var(--color-border);
}

.wait {
  padding: var(--space-12) var(--space-16);
}

.lines {
  margin: var(--border-thick);
  padding-block: var(--space-8);
  overflow: auto;
  font: var(--text-code);
}

/* Here the numbers are only numbers. */
.lines :deep(.gutter) {
  cursor: auto;
  color: var(--color-text-muted);
  text-decoration: none;
}

@container (max-width: 640px) {
  .pages {
    grid-auto-flow: row;
    grid-auto-rows: minmax(0, 1fr);
  }

  .pages > * + * {
    border-inline-start: 0;
    border-top: var(--border-thin) solid var(--color-border);
  }
}
</style>
