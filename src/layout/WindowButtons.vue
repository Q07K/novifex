<script setup>
// The buttons of the window. On Windows they only show what frame.rs says, because something of Windows lies over them and
// gets the mouse. A click comes here from a screen reader. On the other systems, the mouse comes here itself.
import { reactive } from 'vue'
import { windowDo } from '../host.js'
import { system } from '../system.js'
import { buttons, frame, nameOfButtons } from './frame.js'

const mouse = system === 'windows' ? frame : reactive({ over: null, down: null })
const hear = system === 'windows' ? {} : {
  pointermove: ({ target }) => (mouse.over = numberOf(target)),
  pointerleave: () => Object.assign(mouse, { over: null, down: null }),
  pointerdown: ({ target, button }) => button === 0 && (mouse.down = numberOf(target)),
  pointerup: () => (mouse.down = null),
  // The window may be gone from under the mouse, and nobody says so.
  click: () => Object.assign(mouse, { over: null, down: null }),
}
/** From left to right, or null. */
function numberOf(target) {
  const button = target.closest('button')
  return button && [...button.parentElement.children].indexOf(button)
}
</script>

<template>
  <div class="window" role="group" :aria-label="nameOfButtons()" v-on="hear">
    <button v-for="({ act, name, path }, n) in buttons" :key="act" type="button" tabindex="-1" :class="[act, { over: mouse.over === n, down: mouse.down === n && mouse.over === n }]" :aria-label="name" @click="windowDo(act)">
      <!-- A 10px mark in the 16px that every other icon has. -->
      <svg viewBox="-3 -3 16 16" width="16" height="16" aria-hidden="true"><path :d="path" /></svg>
    </button>
  </div>
</template>

<style scoped>
/* The sizes are those that Windows gives its own buttons, in the row of tabs. The same as in frame.rs. */
.window {
  position: fixed;
  inset: 0 0 auto auto;
  z-index: 4;
  display: flex;
}

button {
  display: grid;
  place-items: center;
  width: 48px;
  height: 40px;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--color-text);
}

.over {
  background: var(--color-hover);
}

.down {
  background: var(--color-active);
}

.close.over {
  background: var(--color-danger-solid);
  color: var(--color-on-danger);
}

.close.down {
  background: var(--color-danger-solid-active);
}

/* A contrast theme of Windows takes away every ground of a button. */
@media (forced-colors: active) {
  .over {
    outline: var(--border-thick) solid Highlight;
    outline-offset: -2px;
  }

  .down {
    outline-width: 4px;
    outline-offset: -4px;
  }
}

path {
  fill: none;
  stroke: currentColor;
}
</style>
