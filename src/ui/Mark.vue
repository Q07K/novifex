<!-- The mark of Novifex alone, at the size of an icon. -->
<template>
  <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
    <path class="brackets" d="M5 1H1v14h4v-2H4V3h1zM11 1h4v14h-4v-2h1V3h-1z" />
    <path class="stroke" d="M4 4h3.5L12 12H8.5z" />
  </svg>
</template>

<style scoped>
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
