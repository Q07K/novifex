<script setup>
// Which design? Shown when the pane has a folder but no file yet.
import { PenTool } from '../ui/icons.js'
import { onMounted, onUnmounted, ref } from 'vue'
import { ask, on } from '../engine.js'
import Banner from '../ui/Banner.vue'
import Button from '../ui/Button.vue'
import Empty from '../ui/Empty.vue'
import Field from '../ui/Field.vue'
import { t } from './words.js'

const props = defineProps({
  folder: { type: String, required: true },
  /** The last name that did not work: {path, why}. */
  refused: { type: Object, default: null },
})
const emit = defineEmits(['pick'])
const files = ref(null)
const problem = ref('')
const name = ref(props.refused?.path ?? 'design/page.fig')

async function read() {
  problem.value = ''
  try {
    files.value = await ask('design', 'files', { folder: props.folder })
    const taken = new Set(files.value.map((file) => file.toLowerCase()))
    for (let n = 2; taken.has(name.value); n++) name.value = `design/page-${n}.fig`
  } catch (error) {
    problem.value = error.message
  }
}

function make() {
  const path = name.value.trim()
  if (path) emit('pick', path.toLowerCase().endsWith('.fig') ? path : `${path}.fig`, true)
}

/** Files come and go while this page is open, for example with an undo. The name in the field stays. */
const again = async () => (files.value = await ask('design', 'files', { folder: props.folder }).catch(() => files.value))
const stop = on('changed', again)
onMounted(() => {
  read()
  window.addEventListener('focus', again)
})
onUnmounted(() => {
  stop()
  window.removeEventListener('focus', again)
})
</script>

<template>
  <div class="start">
    <Empty :icon="PenTool" :title="t('startTitle')" :text="t('startText')" />
    <form @submit.prevent="make">
      <Field v-slot="{ id, invalid, described }" :label="t('newDesign')" :error="refused?.path === name ? refused.why : ''">
        <div class="line">
          <input :id="id" v-model="name" class="input" :placeholder="t('fileName')" spellcheck="false" :aria-invalid="invalid" :aria-describedby="described" />
          <Button kind="primary" :disabled="!name.trim()" @click="make">{{ t('make') }}</Button>
        </div>
      </Field>
    </form>
    <section>
      <h3>{{ t('designs') }}</h3>
      <Banner v-if="problem" tone="danger" :text="problem"><Button @click="read">{{ t('tryAgain') }}</Button></Banner>
      <p v-else-if="files && !files.length" class="muted">{{ t('none') }}</p>
      <button v-for="file in files" :key="file" type="button" class="row" @click="emit('pick', file)">
        <PenTool :size="16" aria-hidden="true" /><span class="clip">{{ file }}</span>
      </button>
    </section>
  </div>
</template>

<style scoped>
.start {
  display: grid;
  gap: var(--space-24);
  align-content: start;
  width: min(100%, calc(var(--layout-reading) + 2 * var(--space-24)));
  margin: 0 auto;
  padding: var(--space-24);
}

.line {
  display: flex;
  gap: var(--space-8);
}

section {
  display: grid;
  gap: var(--space-4);
}
</style>
