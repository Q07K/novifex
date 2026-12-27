<script setup>
// A bar from 0 to 100 with its number, so that it can be read without seeing the bar.
defineProps({ points: { type: Number, required: true }, strong: Boolean })
</script>

<template>
  <span class="bar numbers" :class="{ strong }">
    <span class="track" aria-hidden="true"><span :style="{ width: `${points}%` }" /></span>
    <span class="number">{{ Math.round(points) }}</span>
  </span>
</template>

<style scoped>
.bar {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  min-width: 96px;
}

.track {
  flex: 1;
  height: 8px;
  border-radius: var(--radius-4);
  background: var(--color-active);
}

.track > span {
  display: block;
  height: 100%;
  border-radius: var(--radius-4);
  background: var(--color-accent);
}

.number {
  min-width: 24px;
  text-align: end;
}

.strong .number {
  font-weight: var(--weight-semibold);
}
</style>
