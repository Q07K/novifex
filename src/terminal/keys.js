// Which keys the shell gets while the keyboard is in a terminal, and which ones do something of ours.

/** Those of layout/keys.js that mean nothing in a shell. All its others, such as Ctrl+W, belong to the shell here. */
const WINDOW = ['Ctrl+Tab', 'Ctrl+Shift+Tab', 'F6', 'Shift+F6', 'Ctrl+Shift+T', 'Ctrl+Shift+N', 'Ctrl+Shift+Backslash', 'Ctrl+Shift+PageUp', 'Ctrl+Shift+PageDown', 'Ctrl+Backquote', 'Ctrl+Semicolon']
/** The browser under our page makes everything larger and smaller with them. A shell never hears of them. */
const ZOOM = ['Ctrl+Equal', 'Ctrl+Shift+Equal', 'Ctrl+Minus', 'Ctrl+Digit0', 'Ctrl+NumpadAdd', 'Ctrl+NumpadSubtract', 'Ctrl+Numpad0']

/** The Latin letter of a key. With the Korean keyboard `key` is another letter or "Process". */
const letterOf = ({ key, code }) => (/^[a-z]$/i.test(key) ? key.toUpperCase() : /^Key([A-Z])$/.exec(code)?.[1])
/** Alt with Ctrl writes letters on some keyboards. */
const hasCtrl = ({ ctrlKey, altKey, metaKey }) => ctrlKey && !altKey && !metaKey

/** "copy", "paste", "find", "window" for a key of the app, or "shell". */
export function actionOf(event, hasSelection) {
  if (event.altKey || event.metaKey) return 'shell'
  const name = `${event.ctrlKey ? 'Ctrl+' : ''}${event.shiftKey ? 'Shift+' : ''}${letterOf(event) ?? event.code}`
  if (WINDOW.includes(name) || ZOOM.includes(name)) return 'window'
  if (name === 'Ctrl+Shift+C' || (name === 'Ctrl+C' && hasSelection)) return 'copy'
  if (name === 'Ctrl+V' || name === 'Ctrl+Shift+V') return 'paste'
  return name === 'Ctrl+Shift+F' ? 'find' : 'shell'
}

/** Whether the browser does something of its own with a key, such as loading the page again with Ctrl+R or F5. */
export const isOfBrowser = (event) => hasCtrl(event) || /^F\d+$/.test(event.key)

/** What the shell gets for a key that also ends a letter: Ctrl with a letter, Escape, Enter and Tab. Otherwise ''. */
export function bytesOf(event) {
  const letter = letterOf(event)
  if (hasCtrl(event)) return letter && !event.shiftKey ? String.fromCharCode(letter.charCodeAt(0) - 64) : ''
  if (event.altKey || event.metaKey) return ''
  if (event.code === 'Tab') return event.shiftKey ? '\x1b[Z' : '\t'
  return { Escape: '\x1b', Enter: '\r', NumpadEnter: '\r' }[event.code] ?? ''
}

const HANGUL = /[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]/

/**
 * While the Korean keyboard is on, the IME gets every key first, and the browser only says 229. xterm 6.0.0 takes that
 * for a letter, so Ctrl+C and Escape never reach the shell, and in the middle of a letter Enter and Tab may not either
 * (https://github.com/xtermjs/xterm.js/issues/6065). This does what such a key means, after the letter that it ends.
 * Some IMEs then send the key once more as a real one, which must not count twice.
 */
export function imeKeys() {
  let composing = false
  /** A key that was pressed inside of a letter: { code, run }. */
  let inside = null
  /** Keys that are to run in a moment. xterm sends the letter in a moment, too, and began to wait before us. */
  let soon = []
  /** The key that has just run, until it is let go. */
  let twin = ''

  function later(key) {
    soon.push(key)
    setTimeout(() => {
      if (!soon.includes(key)) return
      soon = soon.filter((other) => other !== key)
      twin = key.code
      key.run()
    })
  }

  return {
    begin: () => (composing = true),
    /** `text` is what was written in the end. In Japanese and Chinese, Enter and Escape choose there and end nothing else. */
    end(text) {
      composing = false
      if (inside && HANGUL.test(text)) later(inside)
      inside = null
    },
    /** For every key that goes down. `run` does what it means, or is null. Answers true if nobody else may take it. */
    down({ keyCode, code, ctrlKey }, run) {
      if (keyCode === 229) {
        // Another key: the letter goes on, so the one before was for the IME.
        inside = null
        twin = ''
        if (!run || !(composing || ctrlKey || code === 'Escape')) return false
        if (composing) inside = { code, run }
        else later({ code, run })
        return true
      }
      // The real one was faster. It does the work itself.
      soon = soon.filter((key) => key.code !== code)
      const isTwin = twin === code
      twin = ''
      return isTwin
    },
    up: ({ code }) => code === twin && (twin = ''),
  }
}

/** Whether xterm itself sends this: it answers what a program asks it, or says that the keyboard came or went. */
export const isAnswer = (text) => /^\x1b(?:\[[?>=]?[\d;]*(?:\$y|[cnRt])$|\[[IO]$|[\]P])/.test(text)
