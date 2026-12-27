<script setup>
// The frame of every pane: a bar, and the content below, which scrolls unless `fixed`. The tab says already what the pane is, so the
// bar says something else about it: <template #title><Icon /><span class="main">…</span><span class="more">…</span></template>
defineProps({ title: { type: String, required: true }, fixed: Boolean })
</script>

<template>
  <section class="pane" :aria-label="title">
    <header class="spread">
      <h2 :class="$slots.title ? 'unseen' : 'clip'" :title="title">{{ title }}</h2>
      <div v-if="$slots.title" class="about"><slot name="title" /></div>
      <div class="buttons"><slot name="buttons" /></div>
    </header>
    <div class="content" :class="{ fixed }"><slot /></div>
  </section>
</template>

<style scoped>
.pane {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  grid-template-columns: minmax(0, 1fr);
  height: 100%;
  min-width: 0;
  background: var(--color-canvas);
}

header {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-height: 48px;
  padding: 0 var(--space-16);
  /* The line of a 48px bar is 24px, so what stands in it is 12px from its top. */
  line-height: 24px;
}

h2 {
  flex: 1;
}

.about {
  display: flex;
  flex: 1;
  align-items: center;
  gap: var(--space-8);
  min-width: 0;
}

.about > :slotted(svg) {
  flex: none;
}

.about > :slotted(.main) {
  font-weight: var(--weight-medium);
}

/* It is cut off long before the main part, which would lose its last letter for a hundredth of a pixel. */
.about > :slotted(.more) {
  flex: 0 100000 auto;
  color: var(--color-text-muted);
  font: var(--text-caption);
}

.buttons {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-8);
}

.content {
  min-height: 0;
  overflow: auto;
}

.fixed {
  overflow: clip;
}
</style>
