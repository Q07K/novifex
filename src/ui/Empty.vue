<script setup>
// What a pane shows when there is nothing yet. Buttons go into the slot.
defineProps({ icon: { type: [Object, Function], default: null }, title: { type: String, required: true }, text: { type: String, default: '' } })
</script>

<template>
  <div class="empty">
    <component :is="icon" v-if="icon" :size="24" aria-hidden="true" />
    <h1>{{ title }}</h1>
    <p v-if="text" class="muted">{{ text }}</p>
    <div v-if="$slots.default" class="more"><slot /></div>
  </div>
</template>

<style scoped>
.empty {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: var(--space-8);
  max-width: calc(var(--layout-reading) + 2 * var(--space-24));
  margin: auto;
  padding: var(--space-24);
  justify-items: center;
  text-align: center;
  overflow-wrap: anywhere;
}

.more {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-8);
  margin-top: var(--space-8);
  justify-content: center;
}
</style>
