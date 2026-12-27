<script setup>
// A checkbox with its text: <Check v-model="on">Ask before running a command</Check>
const on = defineModel({ type: Boolean })
defineProps({ disabled: Boolean })
</script>

<template>
  <label class="check">
    <input v-model="on" type="checkbox" :disabled="disabled" />
    <span><slot /></span>
  </label>
</template>

<style scoped>
.check {
  display: flex;
  gap: var(--space-8);
  min-height: var(--control-small);
  align-items: center;
}
</style>
