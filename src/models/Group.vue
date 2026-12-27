<script setup>
// A part of a settings page. With `from`, it shows where its value comes from.
import From from './From.vue'

defineProps({ title: { type: String, required: true }, text: { type: String, default: '' }, from: { type: String, default: '' } })
</script>

<template>
  <section>
    <header>
      <h2>{{ title }}</h2>
      <From v-if="from" :from="from" />
      <slot name="buttons" />
    </header>
    <p v-if="text" class="muted">{{ text }}</p>
    <slot />
  </section>
</template>

<style scoped>
section {
  display: grid;
  gap: var(--space-8);
  min-width: 0;
}

header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-8);
  min-height: var(--control-medium);
}
</style>
