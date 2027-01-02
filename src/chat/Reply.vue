<script setup>
// What the model wrote: finished, being written, or cut off.
import { CirclePause, GitFork, OctagonX, MessageCirclePlus, TriangleAlert } from '../ui/icons.js'
import { computed, inject } from 'vue'
import { startDrag } from '../pieces.js'
import Button from '../ui/Button.vue'
import Copy from './Copy.vue'
import Markdown from './Markdown.vue'
import { quoteOf } from './said.js'
import { t, timeOf } from './texts.js'

const props = defineProps({
  row: { type: Object, required: true },
  /** The model went on to work after this. */
  between: Boolean,
  /** The button to go on stands right below, so "you stopped here" says nothing more. */
  resumable: Boolean,
})
const chat = inject('chat')
const cut = computed(() => ({ '': '', person: t(props.row.text ? 'cutPerson' : 'stoppedPerson'), length: t('cutLength') })[props.row.cut] ?? t('cutServer'))
const quote = () => quoteOf(props.row.text, t('fromReply'))
</script>

<template>
  <div class="reply">
    <Markdown v-if="row.text" :text="row.text" :unfinished="row.live || Boolean(row.cut)" />
    <p v-if="cut && !(resumable && row.cut === 'person' && row.text)" class="cut caption muted"><component :is="row.cut === 'person' ? CirclePause : row.cut === 'length' ? TriangleAlert : OctagonX" :size="16" aria-hidden="true" />{{ cut }}</p>
    <!-- The place is kept while the text is written, or the end would jump when it is finished. -->
    <div v-if="row.text" class="actions" :class="{ between }">
      <slot v-if="row.live" />
      <template v-else>
        <Copy :text="row.text" />
        <Button kind="quiet" size="small" :icon="MessageCirclePlus" :label="t('quoteDrag')" draggable="true" @dragstart="startDrag($event, quote())" @click="chat.quote(quote())" />
        <Button v-if="chat.fork" kind="quiet" size="small" :icon="GitFork" :label="t('forkAbout')" @click="chat.fork(row.line)" />
        <time class="caption muted numbers">{{ timeOf(row.at) }}</time>
      </template>
    </div>
  </div>
</template>

<style scoped>
.between {
  position: absolute;
  top: 0;
  right: 0;
  border-radius: var(--radius-4);
  background: var(--color-canvas);
}

/* While its buttons cannot be seen, it must not hide the end of the first line. */
.reply:not(:hover, :focus-within) .between {
  background: none;
}

.reply {
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-4);
}

.cut {
  display: flex;
  gap: var(--space-4);
}
</style>
