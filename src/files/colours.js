// The colours of code. highlight.js reads the text; what it finds becomes parts of lines and never HTML.

/** Longer files stay plain. Reading them would hold up the screen. */
const LONGEST = 512 * 1024
const MOST_LINES = 10_000
/** Part.vue shows no more of a line. The time for one long word grows with the square of its length. */
const LONGEST_LINE = 5000

/** [light, dark]. The tokens have no colours for code yet: the later redesign should take these into design/novifex.fig. */
export const COLOURS = {
  comment: ['#605a54', '#b6b2ad'],
  keyword: ['#7a3594', '#d3aef2'],
  string: ['#176b39', '#7ed3a0'],
  number: ['#8a3d0c', '#f2b27c'],
  title: ['#1f528f', '#9cc4f5'],
  type: ['#0b5f66', '#7cd0d6'],
  name: ['#97264f', '#f5a8bf'],
  meta: ['#6b5200', '#dfc26a'],
}
/** For the `style` of whatever shows code. */
export const codeColours = Object.fromEntries(Object.entries(COLOURS).map(([kind, [light, dark]]) => [`--code-${kind}`, `light-dark(${light}, ${dark})`]))

/** The first word of a scope of highlight.js → a colour. '' is plain text also inside of something that has a colour. */
const KINDS = {
  comment: 'comment', quote: 'comment',
  keyword: 'keyword', literal: 'keyword', name: 'keyword', 'selector-tag': 'keyword', 'template-tag': 'keyword', deletion: 'name',
  string: 'string', regexp: 'string', char: 'string', link: 'string', code: 'string', addition: 'string',
  number: 'number', symbol: 'number', bullet: 'number',
  title: 'title', section: 'title', 'selector-class': 'title', 'selector-id': 'title',
  type: 'type', built_in: 'type', class: 'type',
  attr: 'name', attribute: 'name', property: 'name', variable: 'name', 'template-variable': 'name', 'selector-attr': 'name', 'selector-pseudo': 'name',
  meta: 'meta',
  subst: '', tag: '',
}

const LANGUAGES = {
  bash: () => import('highlight.js/lib/languages/bash'),
  c: () => import('highlight.js/lib/languages/c'),
  cmake: () => import('highlight.js/lib/languages/cmake'),
  cpp: () => import('highlight.js/lib/languages/cpp'),
  csharp: () => import('highlight.js/lib/languages/csharp'),
  css: () => import('highlight.js/lib/languages/css'),
  dart: () => import('highlight.js/lib/languages/dart'),
  diff: () => import('highlight.js/lib/languages/diff'),
  dockerfile: () => import('highlight.js/lib/languages/dockerfile'),
  dos: () => import('highlight.js/lib/languages/dos'),
  go: () => import('highlight.js/lib/languages/go'),
  gradle: () => import('highlight.js/lib/languages/gradle'),
  graphql: () => import('highlight.js/lib/languages/graphql'),
  ini: () => import('highlight.js/lib/languages/ini'),
  java: () => import('highlight.js/lib/languages/java'),
  javascript: () => import('highlight.js/lib/languages/javascript'),
  json: () => import('highlight.js/lib/languages/json'),
  kotlin: () => import('highlight.js/lib/languages/kotlin'),
  less: () => import('highlight.js/lib/languages/less'),
  lua: () => import('highlight.js/lib/languages/lua'),
  makefile: () => import('highlight.js/lib/languages/makefile'),
  markdown: () => import('highlight.js/lib/languages/markdown'),
  php: () => import('highlight.js/lib/languages/php'),
  powershell: () => import('highlight.js/lib/languages/powershell'),
  python: () => import('highlight.js/lib/languages/python'),
  ruby: () => import('highlight.js/lib/languages/ruby'),
  rust: () => import('highlight.js/lib/languages/rust'),
  scss: () => import('highlight.js/lib/languages/scss'),
  sql: () => import('highlight.js/lib/languages/sql'),
  swift: () => import('highlight.js/lib/languages/swift'),
  typescript: () => import('highlight.js/lib/languages/typescript'),
  xml: () => import('highlight.js/lib/languages/xml'),
  yaml: () => import('highlight.js/lib/languages/yaml'),
}
/** Languages that stand inside of others. */
const INSIDE = { xml: ['css', 'javascript'], javascript: ['xml'], typescript: ['xml'], markdown: ['xml'], php: ['xml'] }

const ENDINGS = {
  bash: 'sh bash zsh', c: 'c h', cmake: 'cmake', cpp: 'cpp cc cxx hpp hh ino', csharp: 'cs', css: 'css', dart: 'dart', diff: 'diff patch', dockerfile: 'dockerfile',
  dos: 'bat cmd', go: 'go', gradle: 'gradle', graphql: 'graphql gql', ini: 'toml ini cfg conf properties env editorconfig gitconfig', java: 'java', javascript: 'js mjs cjs jsx',
  json: 'json jsonc json5 webmanifest map', kotlin: 'kt kts', less: 'less', lua: 'lua', makefile: 'mk makefile', markdown: 'md markdown mdx', php: 'php', powershell: 'ps1 psm1 psd1',
  python: 'py pyi pyw', ruby: 'rb rake gemfile', rust: 'rs', scss: 'scss sass', sql: 'sql', swift: 'swift', typescript: 'ts mts cts tsx', xml: 'xml html htm xhtml vue svelte svg csproj plist xaml', yaml: 'yml yaml',
}
const BY_ENDING = new Map(Object.entries(ENDINGS).flatMap(([language, endings]) => endings.split(' ').map((ending) => [ending, language])))
const BY_NAME = new Map([['cargo.lock', 'ini'], ['cmakelists.txt', 'cmake']])

/** A name of `LANGUAGES`, or ''. */
export function languageOf(path) {
  const name = path.split('/').at(-1).toLowerCase()
  return BY_NAME.get(name) ?? BY_ENDING.get(name.split('.').at(-1)) ?? ''
}

/** Takes what highlight.js finds: `lines` has the parts of each line, [text, kind]. It builds no HTML. */
class Lines {
  lines = [[]]
  kinds = ['']

  addText(text) {
    text.split('\n').forEach((part, n) => {
      if (n) this.lines.push([])
      const [line, kind] = [this.lines.at(-1), this.kinds.at(-1)]
      if (part && line.at(-1)?.[1] === kind) line.at(-1)[0] += part
      else if (part) line.push([part, kind])
    })
  }

  // It has two names for the same thing and uses both.
  startScope(scope) {
    this.kinds.push(KINDS[scope.split('.')[0]] ?? this.kinds.at(-1))
  }
  openNode(scope) {
    this.startScope(scope)
  }

  endScope() {
    this.kinds.pop()
  }
  closeNode() {
    this.endScope()
  }

  __addSublanguage({ lines }) {
    lines.forEach((parts, n) => {
      if (n) this.lines.push([])
      this.lines.at(-1).push(...parts)
    })
  }

  finalize() {}

  toHTML() {
    return ''
  }
}

let engine
const ready = new Map()
async function load(name) {
  engine ??= import('highlight.js/lib/core').then(({ default: whole }) => {
    const own = whole.newInstance()
    own.configure({ __emitter: Lines })
    return own
  })
  const own = await engine
  if (!ready.has(name)) ready.set(name, LANGUAGES[name]().then(({ default: language }) => own.registerLanguage(name, language)))
  await ready.get(name)
  return own
}

/** The parts of each line, or null for a file that stays plain. `text` has only \n between its lines. */
export async function colourLines(path, text) {
  const language = languageOf(path)
  if (!language || text.length > LONGEST) return null
  const all = text.split('\n', MOST_LINES + 2)
  if (all.length > MOST_LINES + 1 || all.some((line) => line.length > LONGEST_LINE)) return null
  await Promise.all((INSIDE[language] ?? []).map(load))
  const own = await load(language)
  const { errorRaised, _emitter } = own.highlight(text, { language, ignoreIllegals: true })
  return errorRaised ? null : _emitter.lines
}
