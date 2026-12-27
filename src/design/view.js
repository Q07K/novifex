// How pages are looked at. It stays the same from one result to the next.
import { reactive } from 'vue'

const chosen = document.documentElement.dataset.theme
export const view = reactive({ width: 0, dark: chosen ? chosen === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches })
