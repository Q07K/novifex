// The way between an xterm and the shell of its tab, which lives in src-tauri/src/terminal.rs. The shell does not need
// this page: the page may load again or the tab may move to another window, and then `start` takes the same shell up again.
import { shallowReactive } from 'vue'

/** A program that is this far ahead of the screen waits, see `AHEAD` in src-tauri/src/terminal/screen.rs. It should not have to. */
const TELL = 64 * 1024

/** `host` has the functions of host.js. `ready` is called when all that was printed before is on the screen. */
export function shellOf(term, id, host, ready) {
  /** stage: "starting", "ready" or "failed" with `why`. `ended`: the code of the shell, or null. */
  const state = shallowReactive({ stage: 'starting', why: '', shell: '', name: '', number: 0, busy: false, ended: null })
  /** Numbers of bytes since the shell began: drawn by xterm, told to the shell, and printed before this page came. */
  let [drawn, told, until] = [0, 0, 0]
  /** The end of the shell, as long as its last words are not drawn. */
  let end = null
  /** Goes up with each start. What an earlier one still says counts for nothing. */
  let turn = 0

  function settle() {
    // First, because what waits for a shell that is ready must not go into one that is gone.
    if (end && drawn >= end.at) state.ended = end.ended
    if (state.stage === 'starting' && drawn >= until) {
      state.stage = 'ready'
      ready()
    }
  }

  async function start({ folder, shell }) {
    const mine = ++turn
    Object.assign(state, { stage: 'starting', why: '', busy: false, ended: null })
    end = null
    // They may come before the answer, which says what they are.
    let early = []
    const write = (part) => term.write(part, () => {
      if (mine !== turn) return
      drawn += part.length
      if (drawn - told >= TELL) {
        told = drawn
        host.seenOf(id, drawn).catch(() => {})
      }
      settle()
    })
    const bytes = (part) => mine === turn && (early ? early.push(part) : write(part))
    const hear = (event) => {
      if (mine !== turn) return
      if ('busy' in event) state.busy = event.busy
      else end = event
      if (!early) settle()
    }
    try {
      const { cols: columns, rows } = term
      const opened = await host.openTerminal({ id, folder, shell, columns, rows }, { bytes, state: hear })
      if (mine !== turn) return
      Object.assign(state, { shell: opened.shell, name: opened.name, number: opened.number })
      if (opened.build) term.options.windowsPty = { backend: 'conpty', buildNumber: opened.build }
      // What was printed before was made for that size.
      if (opened.again) term.resize(opened.columns, opened.rows)
      drawn = told = opened.from
      until = opened.until
      const first = early
      early = null
      first.forEach(write)
      settle()
    } catch (error) {
      if (mine === turn) Object.assign(state, { stage: 'failed', why: error.message })
    }
  }

  // Each call takes a way of its own to the shell, so the next one waits for the one before.
  let typed = ''
  let typing = false
  async function send() {
    if (typing || !typed) return
    typing = true
    const now = typed
    typed = ''
    await host.typeInto(id, now).catch(() => {})
    typing = false
    send()
  }
  term.onData((text) => {
    // xterm answers questions of programs by itself. The old ones have been answered long ago.
    if (state.stage !== 'ready' || state.ended !== null) return
    typed += text
    send()
  })
  term.onResize(({ cols, rows }) => state.stage === 'ready' && host.resizeTerminal(id, cols, rows).catch(() => {}))

  return {
    state,
    start,
    /** Ends the shell and everything in it, and begins with a new one. */
    async again(at) {
      const mine = ++turn
      typed = ''
      state.stage = 'starting'
      await host.closeTerminal(id).catch(() => {})
      // The tab was closed in the meantime.
      if (mine !== turn) return
      term.reset()
      return start(at)
    },
    /** The page lets go of it. The shell goes on. */
    leave: () => turn++,
  }
}
