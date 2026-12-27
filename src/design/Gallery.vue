<script setup>
// Design systems to start from. Each one is shown with a real page.
import { Maximize2, Moon } from '../ui/icons.js'
import { computed, onMounted, ref } from 'vue'
import { ask } from '../engine.js'
import { open } from '../layout/layout.js'
import { addPiece, piece } from '../pieces.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Dialog from '../ui/Dialog.vue'
import { language } from '../words.js'
import { toPage } from './page.js'
import Stage from './Stage.vue'
import { t } from './texts.js'
import { view } from './view.js'

const props = defineProps({ folder: { type: String, required: true }, chat: { type: String, default: '' } })
const emit = defineEmits(['told'])

const templates = ref([])
const error = ref('')
const busy = ref('')
const done = ref(false)
const close = ref(null)
const ours = ['ledger', 'essay', 'poster', 'pocket']
const name = (template) => (ours.includes(template.id) ? t(template.id) : template.title)
const about = (template) => (ours.includes(template.id) ? t(`${template.id}Text`) : template.about)

const shown = computed(() => templates.value.map((template) => ({ ...template, page: template.pages[language.value] })))

async function read() {
  error.value = ''
  try {
    const all = await ask('design', 'templates')
    const inLanguage = (page, n) => toPage('html', page.replace(/\{\{([^|{}]*)\|([^{}]*)\}\}/g, (_, ...both) => both[n]))
    templates.value = await Promise.all(all.map(async (template) => ({ ...template, pages: { en: await inLanguage(template.page, 0), ko: await inLanguage(template.page, 1) } })))
  } catch (failed) {
    error.value = failed.message
  }
}
onMounted(read)

async function apply(template) {
  busy.value = template.id
  error.value = ''
  try {
    await ask('design', 'apply', { folder: props.folder, template: template.id })
    done.value = true
  } catch (failed) {
    error.value = failed.message
  } finally {
    busy.value = ''
    close.value = null
  }
}

function tell() {
  addPiece(props.chat || 'new', piece({ kind: 'file', title: 'DESIGN.md', from: 'DESIGN.md, tokens.css', text: t('tellText') }))
  open(props.chat ? { pane: 'chat', chat: props.chat } : { pane: 'new', folder: props.folder }, { where: 'side' })
  emit('told')
}
</script>

<template>
  <div class="gallery">
    <Banner v-if="error" tone="danger" :text="error"><Button v-if="!templates.length" size="small" @click="read">{{ t('again') }}</Button></Banner>
    <Banner v-if="done" tone="success" :text="t('applied')"><Button size="small" @click="tell">{{ t('tell') }}</Button></Banner>
    <ul>
      <li v-for="template in shown" :key="template.id">
        <div class="thumb"><Stage :page="`${template.page}<style>html { overflow: hidden }</style>`" :title="name(template)" :dark="view.dark" :width="1000" :space="0" inert /></div>
        <div class="about">
          <h3>{{ name(template) }}</h3>
          <p class="muted">{{ about(template) }}</p>
          <div class="tools">
            <Button :busy="busy === template.id" :disabled="done" @click="apply(template)">{{ t('use') }}</Button>
            <Button kind="quiet" :icon="Maximize2" @click="close = template">{{ t('look') }}</Button>
          </div>
        </div>
      </li>
    </ul>
    <Dialog v-if="close" wide :title="name(close)" @close="close = null">
      <div class="large"><Stage :page="shown.find((template) => template.id === close.id).page" :title="name(close)" :dark="view.dark" /></div>
      <template #actions>
        <Button kind="quiet" class="theme" :icon="Moon" :aria-pressed="view.dark" @click="view.dark = !view.dark">{{ t('dark') }}</Button>
        <Button @click="close = null">{{ t('close') }}</Button>
        <Button kind="primary" :busy="busy === close.id" :disabled="done" @click="apply(close)">{{ t('use') }}</Button>
      </template>
    </Dialog>
  </div>
</template>

<style scoped>
.gallery {
  display: grid;
  gap: var(--space-16);
}

ul {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
  gap: var(--space-24) var(--space-16);
  padding: 0;
  list-style: none;
}

li,
.about {
  display: grid;
  align-content: start;
  gap: var(--space-8);
}

.thumb {
  height: 240px;
  overflow: hidden;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
}

.tools {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}

.large {
  height: 60vh;
  overflow: hidden;
  border: var(--border-thin) solid var(--color-border);
  border-radius: var(--radius-8);
}

.theme {
  margin-inline-end: auto;
}

.theme[aria-pressed='true'] {
  background: var(--color-selected);
  font-weight: var(--weight-semibold);
}
</style>
