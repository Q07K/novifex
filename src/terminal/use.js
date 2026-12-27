// What the model does in the terminals of the app. It types only where it started the program itself and the person has not
// typed. Everywhere else it looks, if they say yes. The terminals come from serve.js, so that a test can bring others.
import { isWaiting } from './output.js'

/** What the keys send. The names are those of engine/src/tools/panes.rs. */
const KEYS = { Enter: '\r', 'Ctrl+C': '\x03', 'Ctrl+D': '\x04', Escape: '\x1b', Tab: '\t', Up: '\x1b[A', Down: '\x1b[B', Right: '\x1b[C', Left: '\x1b[D', Backspace: '\x7f' }
/** Lines that one answer shows of what a command printed. */
const LINES = 60
/** A new shell is ready once it shows something and then nothing new for so long. Git Bash can take seconds. */
const READY = 500
const BIRTH = 15_000
/** So long, a command can print nothing before we look whether it is done. Starting a program takes a moment. */
const FIRST = 1000
const QUIET = 400
/** A program that goes on running has said what it wants to say at first. After `LONGEST`, nobody waits any more. */
const STILL = 2500
const LONGEST = 12_000
/** Words of a program that asks for something only the person should type: in the last line, or above a hint in brackets. */
const SECRET = /(?:pass(?:word|phrase|code)|암호|비밀번호|패스워드|인증 ?(?:번호|코드)|\b(?:PIN|OTP|token)\b|(?:verification|security|one-time) code)[^\n]*(?:\n\s*[([][^\n]*)?$/i

/** A prompt without the branch that Git Bash puts at the end of its line. That changes, and the folder stays the same. */
const plain = (text) => text.replace(/ \([^()\n]*\)$/gm, '')

const pause = (ms) => new Promise((done) => setTimeout(done, ms))

/**
 * list(chat): the terminals that this chat may know of, the newest last: [{ id, number, title, seen, live }]. `live` is what live.js
 *   holds. Without a number, no shell is there yet.
 * open({ folder, shell, chat }): opens a new one beside the chat and returns its id. show(id): brings one to the front.
 */
export function terminalUse({ list, open, show, wait = pause, now = Date.now }) {
  /** The chat that opened a terminal, by the id of the terminal. */
  const owner = new Map()
  /** The one that the model of a chat used last. */
  const last = new Map()
  /** What a new shell shows when it is ready: its prompt, of one line or two. */
  const prompts = new Map()
  /** Whether it shows that again. If not, a script may ask something there, or the shell stands in another folder. */
  const isAtPrompt = ({ id, live }) => prompts.has(id) && `\n${plain(live.text(LINES).trimEnd())}`.endsWith(`\n${prompts.get(id)}`)

  const known = (chat) => list(chat).filter(({ number }) => number)
  const isOwn = (chat, { id, live }) => owner.get(id) === chat && !live?.person
  function stateOf({ id, live }) {
    if (!live) return 'starts'
    if (live.ended != null) return `has ended with code ${live.ended}`
    // Some programs leave others behind, such as a server for the next build. The shell is free all the same.
    if (isAtPrompt({ id, live })) return 'waits for a command'
    if (live.busy) return 'a program runs in it'
    if (prompts.has(id)) return 'does not show the prompt that it began with: a script runs in it, or it is in another folder'
    return isWaiting(live.text(1), false) ? 'waits for a command' : 'something may still run in it'
  }
  const named = (one) => `terminal ${one.number}: ${one.live?.name ?? 'a shell'}, ${stateOf(one)}`

  /** Whether its prompt names the folder. Otherwise nobody would see that a command before has changed it. */
  const showsFolder = ({ id, folder }) => prompts.get(id).toLowerCase().includes(folder.split(/[\\/]/).filter(Boolean).at(-1).toLowerCase())

  /** The terminal that a call is for. */
  function meant(chat, { terminal, to = 'look' }) {
    const all = known(chat)
    if (!all.length) throw Error('No terminal is open. terminal_run opens one.')
    if (terminal != null) {
      const one = all.find(({ number }) => number === terminal)
      if (!one) throw Error(`There is no terminal ${terminal}. Open are: ${all.map(named).join('; ')}.`)
      return one
    }
    const newest = all.toReversed()
    if (to === 'type') {
      const used = newest.find(({ id }) => id === last.get(chat))
      // The person may have closed it while they were asked. What was meant for it must not go to another one.
      if (!used && last.has(chat)) throw Error(`The terminal that you used last was closed. Nothing was typed. Give the number of the one you mean. Open are: ${all.map(named).join('; ')}.`)
      return used ?? newest.find((one) => isOwn(chat, one)) ?? newest[0]
    }
    return newest.find(({ seen }) => seen) ?? newest[0]
  }

  /** What it shows, and the others that are there. */
  function told(chat, one, text) {
    const others = known(chat).filter(({ id }) => id !== one.id).map(named)
    const name = named(one)
    return [`${name[0].toUpperCase()}${name.slice(1)}.`, text || '(It shows nothing.)', ...(others.length ? [`(Also open: ${others.join('; ')}.)`] : [])].join('\n')
  }

  const again = (chat, id) => {
    const one = list(chat).find((other) => other.id === id)
    if (!one) throw Error('The user has closed this terminal.')
    return one
  }

  /** Waits until nothing new comes. */
  async function settled(chat, id, { first = FIRST, longest = LONGEST } = {}) {
    const begin = now()
    let since = begin
    let before = null
    for (;;) {
      await wait(150)
      const one = again(chat, id)
      const text = one.live?.text(LINES) ?? ''
      if (text !== before) [before, since] = [text, now()]
      const [all, still] = [now() - begin, now() - since]
      if (one.live?.ended != null || all > longest) return one
      if (all > first && still > (isAtPrompt(one) ? QUIET : STILL)) return one
    }
  }

  async function fresh(chat, { folder, shell }) {
    const id = await open({ folder, shell, chat })
    owner.set(id, chat)
    const begin = now()
    let since = begin
    let before = ''
    while (now() - begin < BIRTH) {
      await wait(100)
      const { live } = again(chat, id)
      if (live?.failed) throw Error(`The terminal did not start: ${live.failed}`)
      if (live?.ended != null) throw Error(`The terminal did not start. It ended with code ${live.ended}.\n${live.text(LINES)}`)
      const text = live?.text(LINES) ?? ''
      if (text !== before) [before, since] = [text, now()]
      if (live && text.trim() && now() - since >= READY) {
        prompts.set(id, plain(text.trimEnd().split(/\n\s*\n/).at(-1)))
        return again(chat, id)
      }
    }
    const one = again(chat, id)
    if (!one.live) throw Error('The terminal did not start.')
    return one
  }

  /** What came since the command was typed: from the line where the shell shows it after its `prompt`. */
  function since(text, prompt, command) {
    const lines = text.split('\n')
    const n = lines.findLastIndex((line) => line.startsWith(prompt) && line.trimEnd().endsWith(command))
    return n < 0 ? text : lines.slice(n).join('\n')
  }

  return {
    where(chat, values) {
      const one = meant(chat, values)
      const own = isOwn(chat, one)
      return JSON.stringify({ terminal: one.number, own, may: own, title: one.title, ...(own && { line: one.live?.text(1) }) })
    },

    look(chat, { terminal, lines = LINES, allowed }) {
      const one = meant(chat, { terminal })
      if (!isOwn(chat, one) && allowed !== one.number) throw Error(`Terminal ${one.number} belongs to the user, and they were not asked. Nothing was read.`)
      if (!one.live) throw Error(`Terminal ${one.number} is still starting. Look again in a moment.`)
      return told(chat, one, one.live.text(lines))
    },

    async run(chat, { command, folder, shell }, stopped) {
      const free = (one) => isOwn(chat, one) && one.live && one.live.ended == null && one.folder === folder && one.shell === shell && isAtPrompt(one) && showsFolder(one)
      const used = list(chat).findLast(free)
      const { id } = used ?? (await fresh(chat, { folder, shell }))
      if (used) show(id, chat)
      last.set(chat, id)
      const { live } = again(chat, id)
      // The person may have begun to type in the meantime.
      if (live.person) throw Error('The user types in this terminal now, so nothing was run. Call this again for another one.')
      if (stopped?.aborted) throw Error('The user stopped the work, so nothing was run.')
      const prompt = live.text(1)
      live.type(`${command}\r`)
      const one = await settled(chat, id)
      return told(chat, one, since(one.live.text(LINES), prompt, command))
    },

    async type(chat, { terminal, text, key }) {
      const one = meant(chat, { terminal, to: 'type' })
      if (!isOwn(chat, one)) throw Error(`The user works in terminal ${one.number} themselves. Nothing was typed.`)
      if (!one.live || one.live.ended != null) throw Error(`Nothing runs in terminal ${one.number} any more. Nothing was typed.`)
      if (text != null && !isAtPrompt(one) && SECRET.test(one.live.text(2))) throw Error('It asks for a password. Nothing was typed. Ask the user to type it into the terminal themselves.')
      last.set(chat, one.id)
      show(one.id, chat)
      one.live.type(key ? KEYS[key] : `${text}\r`)
      const after = await settled(chat, one.id)
      return told(chat, after, after.live.text(LINES))
    },

    /** Whether the model of this chat opened it, and it is still its own. */
    isOwn,
    /** It has left this window or was closed. If it comes back, it is the person who brings it. */
    forget: (id) => owner.delete(id),
  }
}
