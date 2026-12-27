<script setup>
// A picture that the chat changed, as it was and as it is now.
import { ref, watch } from 'vue'
import { ask } from '../engine.js'
import { words } from '../words.js'

/** `look` goes up whenever the files were compared anew: another picture can have the same name and size. */
const props = defineProps({ chat: { type: String, required: true }, path: { type: String, required: true }, look: { type: Number, required: true } })
const t = words({
  en: { was: 'Before', now: 'Now', wait: 'Loading the picture …', broken: 'This cannot be shown as a picture.' },
  ko: { was: '바꾸기 전', now: '지금', wait: '그림을 불러오고 있습니다 …', broken: '그림으로 보여 줄 수 없습니다.' },
})
/** [{ name, src, size, broken }], or null while it loads. */
const sides = ref(null)
const problem = ref('')

watch(() => [props.path, props.look], async ([path, look], [before] = []) => {
  if (path !== before) sides.value = null
  try {
    const found = await ask('work', 'picture', { chat: props.chat, path })
    if (path !== props.path || look !== props.look) return
    // The browser finds out itself what kind of picture it is.
    const now = ['was', 'now'].filter((name) => found[name] != null).map((name) => ({ name, src: `data:image/png;base64,${found[name]}`, size: '', broken: false }))
    if (JSON.stringify(now.map(({ src }) => src)) !== JSON.stringify(sides.value?.map(({ src }) => src))) sides.value = now
    problem.value = ''
  } catch (error) {
    problem.value = error.message
  }
}, { immediate: true })
</script>

<template>
  <p v-if="problem || !sides" class="wait muted" role="status">{{ problem || t('wait') }}</p>
  <div v-else class="pictures">
    <figure v-for="side in sides" :key="side.name">
      <figcaption>{{ t(side.name) }} <span class="muted numbers">{{ side.size }}</span></figcaption>
      <p v-if="side.broken" class="muted">{{ t('broken') }}</p>
      <img v-else :src="side.src" :alt="`${t(side.name)}: ${path}`" @load="side.size = `${$event.target.naturalWidth} × ${$event.target.naturalHeight}`" @error="side.broken = true" />
    </figure>
  </div>
</template>

<style scoped>
.wait {
  padding: var(--space-24) var(--space-16);
  text-align: center;
}

.pictures {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: var(--space-16);
  align-content: start;
  padding: var(--space-16);
  overflow: auto;
}

figure {
  display: grid;
  gap: var(--space-8);
  align-content: start;
  justify-items: start;
  min-width: 0;
  margin: 0;
}

img {
  max-width: 100%;
  border: var(--border-thin) solid var(--color-border);
}
</style>
