// Saves settings at once and tells the pages about it.
import { ref, shallowRef } from 'vue'
import { attempt, saveSettings } from '../store.js'

/** What became of the last change: { saved }, a new object every time, or null before the first one. */
export const last = shallowRef(null)
/** Goes up when switches could not be saved, so that they jump back. */
export const failures = ref(0)

/** Does work that saves something the person has changed. It fails as the work does. */
export async function saving(work) {
  try {
    await work()
    last.value = { saved: true }
  } catch (error) {
    last.value = { saved: false }
    throw error
  }
}

/** `work` is a list of settings, or a function that saves something else. */
export async function save(work) {
  const own = typeof work === 'function'
  const done = await attempt(async () => {
    await saving(own ? work : () => saveSettings(work))
    return true
  })
  // A function knows itself what to show. Starting the page anew would lose what was typed.
  if (!done && !own) failures.value++
  return Boolean(done)
}
