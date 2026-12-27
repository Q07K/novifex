<script setup>
// One line of the three lists: a title with badges, what it is, and the controls at the end.
</script>

<template>
  <li>
    <div class="what">
      <div class="title"><slot name="title" /></div>
      <slot />
    </div>
    <div class="controls"><slot name="controls" /></div>
  </li>
</template>

<style scoped>
li {
  display: flex;
  flex-wrap: wrap;
  align-items: start;
  gap: var(--space-8) var(--space-16);
  padding: var(--space-12) 0;
  border-top: var(--border-thin) solid var(--color-border);
}

li:last-child {
  border-bottom: var(--border-thin) solid var(--color-border);
}

.what {
  display: grid;
  flex: 1 1 280px;
  gap: var(--space-4);
  min-width: 0;
}

.title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-4) var(--space-8);
  min-height: var(--control-small);
}

.controls {
  display: flex;
  flex: none;
  align-items: center;
  gap: var(--space-8);
}
</style>
