// Which paths exist in a folder. Many places of the screen ask at once, for example each path in a chat. All questions of
// one moment go to the engine together, and the answers stay until something may have changed.
import { shallowReactive } from 'vue'
import { ask, on } from '../engine.js'
import { keyOf } from '../layout/same.js'

/** As many as the engine answers at once. */
const AT_ONCE = 300
/** A path that long is none. */
const LONGEST = 400
const folders = new Map()

function make(folder) {
  /** path → {path, folder, size, changed}, or null if there is no such thing. */
  const answers = shallowReactive(new Map())
  let waiting = new Set()
  let timer
  const later = (wait) => (timer ??= setTimeout(send, wait))

  async function send() {
    const all = [...waiting]
    waiting = new Set()
    timer = undefined
    for (let n = 0; n < all.length; n += AT_ONCE) {
      const paths = all.slice(n, n + AT_ONCE)
      const found = await ask('files', 'known', { folder, paths }).catch(() => [])
      paths.forEach((path, at) => {
        const now = found[at]?.path ? found[at] : null
        const old = answers.get(path)
        if (old === undefined || JSON.stringify(old) !== JSON.stringify(now)) answers.set(path, now)
      })
    }
  }

  return {
    /** Undefined until the answer is there. Reading it in a template is enough to hear of it. */
    of(path) {
      if (!path || path.length > LONGEST || path.includes('\n')) return null
      const answer = answers.get(path)
      if (answer === undefined) {
        waiting.add(path)
        later(16)
      }
      return answer
    },
    /** Something may have changed. */
    again() {
      for (const path of answers.keys()) waiting.add(path)
      if (waiting.size) later(200)
    },
  }
}

/** const known = useKnown(folder); known.of('src/a.js')?.path */
export function useKnown(folder) {
  const key = keyOf(folder, '')
  if (!folders.has(key)) folders.set(key, make(folder))
  return folders.get(key)
}

const again = () => folders.forEach((folder) => folder.again())
on('changed', again)
addEventListener('focus', again)
