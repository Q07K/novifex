<script setup>
// Stands where a chat cannot go on, because the copy it worked in was removed.
import { computed, ref } from 'vue'
import { ask } from '../engine.js'
import { open } from '../layout/layout.js'
import { nameOf } from '../projects/projects.js'
import { attempt } from '../store.js'
import Button from '../ui/Button.vue'
import { t } from './texts.js'

const props = defineProps({ card: { type: Object, required: true } })
const folder = computed(() => nameOf(props.card.copy_of))
const busy = ref('')
const goOn = (copy) => attempt(async () => {
  busy.value = String(copy)
  try {
    const { chat } = await ask('chat', 'go_on', { chat: props.card.id, copy })
    open({ pane: 'chat', chat })
  } finally {
    busy.value = ''
  }
})
</script>

<template>
  <section class="gone" :aria-label="t('gone')">
    <p><b>{{ t('gone') }}</b></p>
    <p class="muted">{{ t('goneAbout', { folder }) }}</p>
    <div class="buttons">
      <Button :busy="busy === 'false'" :disabled="Boolean(busy)" @click="goOn(false)">{{ t('goOnThere', { folder }) }}</Button>
      <Button :busy="busy === 'true'" :disabled="Boolean(busy)" @click="goOn(true)">{{ t('goOnCopy') }}</Button>
    </div>
  </section>
</template>

<style scoped>
.gone {
  display: grid;
  gap: var(--space-8);
  padding: var(--space-16);
  border: 0;
  outline: var(--border-thin) solid var(--color-border);
  outline-offset: calc(-1 * var(--border-thin));
  border-radius: var(--radius-8);
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
}
</style>
