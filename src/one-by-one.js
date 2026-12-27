/**
 * Gives a function that runs `work`, but never twice at once. Whoever calls it in the meantime makes it run once more, because what it
 * has read by then may be old. The promise is done when nobody waits any more.
 */
export function oneByOne(work) {
  let underway = null
  let again = false
  async function run() {
    try {
      do {
        again = false
        await work()
      } while (again)
    } finally {
      underway = null
    }
  }
  return () => {
    again = true
    // Not at once: if `work` breaks before it waits for anything, `underway` would be set after it is over.
    return (underway ??= Promise.resolve().then(run))
  }
}
