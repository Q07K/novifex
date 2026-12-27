// When a command may be over. A terminal does not say so, but after Enter its output comes to rest.

/**
 * `run` is called when nothing was printed for `rest` ms after Enter, and never twice within `gap` ms. A command can also be silent for
 * long and do its work after that. So as long as `isBusy()`, whatever it prints later leads to a next call.
 */
export function atRest(run, isBusy, { rest = 1000, gap = 2000, now = () => performance.now() } = {}) {
  let timer
  let waits = false
  let last = -Infinity
  function wait() {
    clearTimeout(timer)
    timer = setTimeout(() => {
      waits = isBusy()
      last = now()
      run()
    }, Math.max(rest, last + gap - now()))
  }
  return {
    typed(text) {
      if (!text.includes('\r')) return
      waits = true
      wait()
    },
    printed: () => waits && wait(),
    end: () => clearTimeout(timer),
  }
}
