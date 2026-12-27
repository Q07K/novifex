<script setup>
// The mark of Novifex and its name. The mark takes the colours of the theme. For 24px and less it has another drawing.
defineProps({ small: Boolean })
</script>

<template>
  <div class="logo" :class="{ small }">
    <svg v-if="small" viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
      <path class="brackets" d="M5 1H1v14h4v-2H4V3h1zM11 1h4v14h-4v-2h1V3h-1z" />
      <path class="stroke" d="M4 4h3.5L12 12H8.5z" />
    </svg>
    <svg v-else viewBox="0 0 64 64" width="40" height="40" aria-hidden="true">
      <path class="brackets" d="M21 8H6v48h15v-8h-5V16h5zM43 8h15v48H43v-8h5V16h-5z" />
      <path class="stroke" d="M16 20h12l20 24H36z" />
    </svg>
    <span>Novifex</span>
  </div>
</template>

<style scoped>
.logo {
  display: flex;
  align-items: center;
  gap: var(--space-8);
  font: var(--text-display);
}

svg {
  flex: none;
  /* The drawing has an empty edge. Without this, the mark stands to the right of the text below. */
  margin-inline-start: calc(-1 * var(--space-4));
}

.small {
  font: inherit;
  font-weight: var(--weight-medium);
}

.small > svg {
  margin: 0;
}

.brackets {
  fill: var(--color-text);
}

.stroke {
  fill: var(--color-accent);
}

@media (forced-colors: active) {
  .brackets,
  .stroke {
    fill: CanvasText;
  }
}
</style>
