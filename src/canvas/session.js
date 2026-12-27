// An open design file. It outlives its pane, so that a design whose tab was closed is there at once when it comes back.
import '@open-pencil/core/runtime-assets/install'
import { createDefaultEditorState, createDocumentGraph, createEditor } from '@open-pencil/core'
import { exportFigFile, parseFigFile } from '@open-pencil/core/io/formats/fig'
import { fontManager } from '@open-pencil/core/text'
import { writeComments } from '@open-pencil/scene-graph/comments'
import { markRaw, reactive } from 'vue'
import { ask } from '../engine.js'
import { fromEngine } from '../engine-words.js'
import { notice, state } from '../store.js'
import { keyOf, sessions, tidyPath } from './serve.js'
import { threadsIn } from './threads.js'
import { t } from './words.js'

const SAVE_AFTER = 1000
/** Designs without a pane that stay in memory. */
const KEPT = 3
const FONT = 'Pretendard'

// Everything comes from the app itself. Text in Korean needs a font that has it.
fontManager.setOnlineFontProviders({ google: false, fontsource: false, bunny: false, fontshare: false })
fontManager.setHostFontLoader(async (family) => {
  if (!family.startsWith(FONT)) return null
  return (await fetch(new URL('../fonts/pretendard/PretendardVariable.woff2', import.meta.url))).arrayBuffer()
})
fontManager.setCJKFallbackFamily(FONT)
const fonts = fontManager.loadFont(FONT, 'Regular').catch(() => null)

const wordsOf = (error) => error.said ?? error.message

function toBytes(base64) {
  const text = atob(base64)
  const bytes = new Uint8Array(text.length)
  for (let n = 0; n < text.length; n++) bytes[n] = text.charCodeAt(n)
  return bytes
}

function toBase64(bytes) {
  return new Promise((done, fail) => {
    const reader = new FileReader()
    reader.onload = () => done(reader.result.slice(reader.result.indexOf(',') + 1))
    reader.onerror = () => fail(reader.error)
    reader.readAsDataURL(new Blob([bytes]))
  })
}

/** "light" or "dark": the setting, or the choice of the system. */
export const theme = () => state.settings.values.screen?.theme || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')

const same = (a, b) => a.length === b?.length && a.every((byte, n) => byte === b[n])
export const parse = (bytes) => parseFigFile(bytes.slice().buffer).catch((error) => {
  console.warn(error)
  throw Error(t('damaged'))
})
/** Tools of their editor that we show. The keys of the others do nothing. */
export const TOOLS = ['SELECT', 'HAND', 'FRAME', 'RECTANGLE', 'ELLIPSE', 'LINE', 'PENCIL', 'TEXT']
/** It stands at the top of the pane. Theirs only brings the key C and the pointer; the rest is in Comments.vue. */
export const COMMENT = 'COMMENT'

const locks = new BroadcastChannel('novifex-canvas')
locks.onmessage = ({ data: { give, force } }) => {
  const session = sessions.get(give)
  if (!session) return
  session.wanted = true
  if (force || !session.panes) session.giveAway()
}

/** Only one window works on a file. Returns the function that lets go of it, or null if another window has it. */
async function claim(key, force) {
  const name = `novifex-canvas:${key}`
  const take = (options) => new Promise((done) => {
    navigator.locks.request(name, options, (lock) => lock ? new Promise((release) => done(release)) : done(null)).catch(() => done(null))
  })
  const free = await take({ ifAvailable: true })
  if (free) return free
  // A window that no longer shows the file gives it away by itself.
  locks.postMessage({ give: key, force })
  return take({ signal: AbortSignal.timeout(force ? 10_000 : 1500) })
}

class Session {
  /** loading, open, missing, broken or elsewhere */
  status = 'loading'
  /** Why it is broken, or why it could not be saved, as the engine says it: the model reads this too. */
  problem = ''
  dirty = false
  saving = false
  /** The file was changed by someone else while there are changes here that are not saved. */
  conflict = false
  /** The file is not there any more, for example because the work that made it was undone. Only the person brings it back. */
  gone = false
  /** The file before the last order to the model: {order, bytes, undone}. */
  before = null
  /** The person looks at `before` now. */
  past = false
  /** The last order to the model that worked on it, see orderOf in serve.js. */
  order = ''
  /** Panes that show it, also behind another tab. */
  panes = 0
  /** Another window has asked for the file. */
  wanted = false
  /** The canvas can draw, so text has its real size. */
  drawn = false
  /** Of the pane that showed it last. */
  size = null
  used = 0
  /** The project of the copy that this was in, if that was removed: {folder, has}, with `has` if there is another design of this name. */
  home = null
  /** Which lists stand next to the canvas where there is room for them. */
  lists = { layers: true, details: true }
  /** The comments in the file, see threads.js, also those that were deleted. */
  threads = []
  /** Comments that are not in the file yet. */
  later = false
  /** The comment that is open: {node, nodes, key, name, page, at} for a new one, with all its layers and that of its note, {thread} or null. */
  comment = null
  /** Comments that are being written, by their thread or layer. */
  notes = {}
  /** The tool that comes back when the key for the hand is let go. */
  under = ''

  constructor(folder, path) {
    Object.assign(this, { folder, path: tidyPath(path, folder), key: keyOf(folder, path) })
  }

  async open({ make = false, force = false } = {}) {
    this.status = 'loading'
    this.problem = ''
    this.release ??= await claim(this.key, force)
    if (!this.release) return this.end('elsewhere')
    try {
      let bytes = await this.read()
      if (!bytes && !make) return this.end('missing')
      const graph = bytes ? await parse(bytes) : createDocumentGraph('design', theme())
      if (!bytes) bytes = await this.write(await exportFigFile(graph))
      this.bytes = bytes
      await fonts
      await this.show(graph)
      this.status = 'open'
    } catch (error) {
      this.problem = wordsOf(error)
      this.end('broken')
    }
  }

  end(status) {
    this.close()
    this.status = status
  }

  /** The bytes on the disk, or null if there is no file. */
  async read() {
    try {
      return toBytes((await ask('design', 'read_file', { folder: this.folder, path: this.path })).base64)
    } catch (error) {
      if (/^There is no /.test(wordsOf(error))) return null
      throw error
    }
  }

  async write(bytes) {
    await ask('design', 'write_file', { folder: this.folder, path: this.path, base64: await toBase64(bytes) })
    return bytes
  }

  async show(graph) {
    const [page] = graph.getPages()
    const editor = createEditor({ graph, state: reactive(createDefaultEditorState(page.id)) })
    this.editor = markRaw(editor)
    this.version = 0
    // Their fitting blows a small design up to many times its size, also on the first visit of a page.
    const { switchPage, zoomToFit, setTool } = editor
    editor.setTool = (tool, options) => {
      this.under = options?.held && tool === 'HAND' ? editor.state.activeTool : ''
      setTool(tool, options)
    }
    const calm = () => editor.state.zoom > 1 && editor.zoomTo100()
    const visited = new Set()
    editor.zoomToFit = () => {
      zoomToFit()
      calm()
    }
    editor.switchPage = async (id) => {
      await switchPage(id)
      if (!visited.has(id)) calm()
      visited.add(id)
    }
    editor.setHostRestrictions({ tools: new Set([...TOOLS, COMMENT]) })
    this.threads = threadsIn(graph)
    await editor.switchPage(page.id)
    editor.onEditorEvent('history:changed', (kind, step) => {
      // Another version of the file was opened.
      if (kind === 'clear') return
      this.dirty = true
      this.version++
      this.saveSoon()
      if (this.before && step?.coalesceKey === this.before.order) this.before.undone = kind === 'undo'
    })
  }

  /**
   * Undo leaves comments alone, so their engine does not tell about them either. With `later`, they reach the file with
   * the next change: an answer that is written at once would look like work of the person, and then the chat could no
   * longer put the file back.
   */
  keepThreads(threads, { later = false } = {}) {
    writeComments(this.editor.graph, threads)
    this.threads = threads
    this.later ||= later
    if (later) return
    this.dirty = true
    this.version++
    this.saveSoon()
  }

  saveSoon() {
    clearTimeout(this.timer)
    this.timer = setTimeout(() => this.save(), SAVE_AFTER)
  }

  /** Writes what has changed. Failures are shown in the pane, or as a notice if there is none. */
  async save() {
    clearTimeout(this.timer)
    if (this.later) this.dirty = true
    while (this.saving) await this.saving
    if (!this.dirty || this.conflict || this.gone || !this.editor) return
    this.saving = this.store()
    await this.saving
    this.saving = null
  }

  async store() {
    const { version } = this
    try {
      const bytes = await exportFigFile(this.editor.graph)
      const disk = await this.read()
      if (!disk && this.bytes) return void (this.gone = true)
      if (disk && !same(disk, this.bytes)) return void (this.conflict = true)
      this.bytes = await this.write(bytes)
      this.problem = ''
      this.later = false
      if (version === this.version) this.dirty = false
      else this.saveSoon()
    } catch (error) {
      const known = this.problem === wordsOf(error)
      this.problem = wordsOf(error)
      if (!this.panes && !known) notice(t('notSaved', { path: this.path, why: fromEngine(this.problem) }), 'problem', this.settled())
    }
  }

  /** A message about a file that is not saved is over when it is, or when its pane says it again. */
  settled() {
    const session = sessions.get(this.key)
    return { until: () => !session?.dirty || session.panes > 0 }
  }

  /** Takes the text that is being typed, and moves by the arrow keys, which are recorded only after a pause. */
  settle() {
    if (this.editor?.state.editingTextId) this.editor.commitTextEdit()
    this.editor?.flushNudge()
  }

  async finish() {
    this.settle()
    await this.save()
  }

  /** A pane is gone. If it moved to another window, that one waits for the file. */
  async leave() {
    this.panes--
    if (this.wanted && !this.panes) await this.giveAway()
    else {
      // Its pane has shown this, so `store` does not tell it again.
      const known = this.problem || this.conflict || this.gone
      await this.finish()
      if (this.dirty && known && !this.panes) notice(t('kept', { path: this.path }), 'problem', this.settled())
    }
  }

  async giveAway() {
    await this.finish()
    // What could not be saved stays where it is.
    if (this.dirty) return
    this.close()
    this.status = 'elsewhere'
  }

  /** Follows a change that someone else made to the file. */
  async compare() {
    if (this.status !== 'open' || this.saving || this.conflict || this.comparing) return
    this.comparing = true
    const { version } = this
    const disk = await this.read().catch(() => undefined)
    if (disk !== undefined && !this.saving && this.status === 'open') {
      const back = this.gone && disk
      this.gone = !disk
      if (disk && !same(disk, this.bytes)) {
        this.settle()
        if (this.dirty) this.conflict = true
        else await this.load(disk, version)
      } else if (back) this.saveSoon()
    }
    this.comparing = false
  }

  /** Shows the file as it is on the disk now. With `version`, only if nothing has changed here since then. */
  async load(bytes, version) {
    clearTimeout(this.timer)
    while (this.saving) await this.saving
    try {
      bytes ??= await this.read()
      if (!bytes) throw Error(t('gone', { path: this.path }))
      const graph = await parse(bytes)
      if (version !== undefined) {
        this.settle()
        if (version !== this.version) return void (this.conflict = true)
      }
      const { editor } = this
      const page = graph.getNode(editor.state.currentPageId) ?? graph.getPages()[0]
      const old = editor.graph
      editor.replaceGraph(graph)
      editor.releaseGraphResources(old)
      Object.assign(this, { bytes, dirty: false, conflict: false, problem: '', before: null, past: false, later: false, threads: threadsIn(graph) })
      clearTimeout(this.timer)
      await editor.switchPage(page.id)
    } catch (error) {
      this.problem = wordsOf(error)
    }
  }

  /** The person wants their own version, not the one on the disk. */
  async keep() {
    // Without a file, a new one is made.
    this.bytes = await this.read().catch(() => this.bytes)
    if (this.gone) this.dirty = true
    this.conflict = this.gone = false
    await this.save()
  }

  /** Whether the design of this name in another folder is the same. Null if there is none. */
  async isIn(folder) {
    const other = await ask('design', 'read_file', { folder, path: this.path }).catch(() => null)
    return other && !this.dirty && same(toBytes(other.base64), this.bytes)
  }

  /** Writes it into another folder, under a name that is free there, and returns that name. */
  async saveIn(folder) {
    this.settle()
    const taken = new Set((await ask('design', 'files', { folder })).map((path) => path.toLowerCase()))
    let { path } = this
    for (let n = 2; taken.has(path.toLowerCase()); n++) path = this.path.replace(/(\.fig)?$/i, `-${n}.fig`)
    await ask('design', 'write_file', { folder, path, base64: await toBase64(await exportFigFile(this.editor.graph)) })
    return path
  }

  /** Lets go of the file. */
  close() {
    clearTimeout(this.timer)
    this.release?.()
    this.release = null
    if (sessions.get(this.key) === this) sessions.delete(this.key)
    if (!this.editor) return
    this.editor.releaseGraphResources()
    this.editor.dispose()
    this.editor = null
  }
}

/** The session of a file; it opens the file if that has not happened yet. */
export async function openFile({ folder, path }, options) {
  const key = keyOf(folder, path)
  let session = sessions.get(key)
  // Its file is gone, and nobody looks at what was in it.
  if (session?.gone && !session.panes && !session.dirty) session = session.close()
  if (!session) {
    session = reactive(new Session(folder, path))
    sessions.set(key, session)
    session.opening = session.open(options)
  }
  session.used = Date.now()
  await session.opening
  for (const old of [...sessions.values()].filter((one) => !one.panes && one !== session).sort((a, b) => b.used - a.used).slice(KEPT)) {
    await old.save()
    if (!old.dirty && !old.panes) old.close()
  }
  return session
}

const unsaved = () => [...sessions.values()].filter((session) => session.dirty)
addEventListener('beforeunload', (event) => {
  sessions.forEach((session) => session.finish())
  // The browser asks whether to leave. Meanwhile the work is written.
  if (unsaved().length) event.preventDefault()
})
addEventListener('blur', () => unsaved().forEach((session) => session.save()))
addEventListener('focus', () => sessions.forEach((session) => session.compare()))
