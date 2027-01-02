<script setup>
// Three dots that light up one after another, where the chat works right now. A pane has them once at most.
</script>

<template>
  <span class="dots" aria-hidden="true"><i /><i /><i /></span>
</template>

<style scoped>
.dots {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: var(--space-4);
}

/* Without the motion all three are lit. */
i {
  width: var(--space-4);
  height: var(--space-4);
  border-radius: var(--radius-full);
  background: var(--color-accent);
  animation: light 1.2s ease-in-out infinite;
}

i:nth-child(2) {
  animation-delay: -1s;
}

i:nth-child(3) {
  animation-delay: -0.8s;
}

@keyframes light {
  0%,
  60%,
  to {
    opacity: 0.25;
  }

  30% {
    opacity: 1;
  }
}
</style>
