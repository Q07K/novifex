// The terminals of this window. Terminal.vue keeps this up to date.
import { shallowReactive } from 'vue'

/**
 * id → { at, number, name, busy, ended, failed, person, text(lines), type(text) }. `number` is what the person and the model call it, or 0
 * before the shell is there. `name` is that of the shell, `ended` its code or null, and `failed` says why it did not start.
 * `text(lines)`: the end of what the terminal shows, without colours. `type(text)`: like the keyboard, but for the model.
 * `person`: whether the person has used it since the page has loaded, with the keys or the mouse.
 * It holds the terminals that were on the screen since the page has loaded. An entry is replaced when something changes.
 */
export const live = shallowReactive(new Map())

/** id → a text that waits to be put into this terminal, see into.js. */
export const brought = shallowReactive(new Map())
