// Small things of this computer that the first picture of a window needs, before the engine can answer.
import { reactive, watch } from 'vue'

/** An object whose changes are still there after a restart. A broken copy counts as none. */
export function kept(name, start) {
  let old = {}
  try {
    old = JSON.parse(localStorage.getItem(name)) ?? {}
  } catch {}
  const same = Object.entries(start).filter(([key, value]) => typeof old[key] === typeof value && Array.isArray(old[key]) === Array.isArray(value))
  const value = reactive({ ...start, ...Object.fromEntries(same.map(([key]) => [key, old[key]])) })
  watch(value, () => localStorage.setItem(name, JSON.stringify(value)))
  return value
}
