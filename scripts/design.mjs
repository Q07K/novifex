// Reads design/novifex.fig and writes everything made from it: the values, the rules, the CSS and the pictures.
import { execFile } from 'node:child_process'
import { createHash } from 'node:crypto'
import { realpathSync } from 'node:fs'
import { copyFile, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const OPENPENCIL = '@open-pencil/cli@0.18.0'
const DESIGN = 'design/novifex.fig'
const PAGES = {
  foundations: 'Design system / Foundations',
  components: 'Design system / Components',
  controls: 'Design system / Controls',
  'windows-and-lists': 'Design system / Windows and lists',
  'conversation-parts': 'Design system / Conversation',
  'code-and-design': 'Design system / Code and design',
  'app-1-start': 'App / 1 Start and models',
  'app-2-conversation': 'App / 2 Conversation',
  'app-3-windows': 'App / 3 Windows',
  'app-4-code': 'App / 4 Code changes',
  'app-5-design': 'App / 5 Design',
  'app-6-settings': 'App / 6 Extensions and settings',
}

// What a variable in the design file cannot hold. Change these here.
const CODE_ONLY = {
  'shadow-overlay': '0 4px 12px var(--color-shadow)',
  'shadow-dialog': '0 8px 32px var(--color-shadow)',
  'duration-fast': '100ms',
  'duration-normal': '200ms',
  'ease-out': 'cubic-bezier(0.2, 0, 0, 1)',
  'z-sticky': '100',
}
const FALLBACK = {
  ui: "'Segoe UI', 'Malgun Gothic', 'Apple SD Gothic Neo', system-ui, sans-serif",
  code: "'Cascadia Mono', Consolas, Menlo, 'Malgun Gothic', monospace",
}

const file = (path) => new URL(`../${path}`, import.meta.url)

export const hashDesign = async () => createHash('sha256').update(await readFile(file(DESIGN))).digest('hex')

export function toCss({ color, weight, font, text, design, ...sizes }) {
  const lines = [
    ...Object.entries(color).map(([name, [light, dark]]) => `--color-${name}: light-dark(${light}, ${dark});`),
    ...Object.entries(sizes).flatMap(([group, values]) =>
      Object.entries(values).map(([name, value]) => `--${group}-${name}: ${value}px;`),
    ),
    ...Object.entries(CODE_ONLY).map(([name, value]) => `--${name}: ${value};`),
    ...Object.entries(weight).map(([name, value]) => `--weight-${name}: ${value};`),
    `--font-ui: '${font.ui} Variable', '${font.ui}', ${FALLBACK.ui};`,
    `--font-code: '${font.code}', ${FALLBACK.code};`,
    ...Object.entries(text).map(
      ([name, { size, line, weight }]) =>
        `--text-${name}: ${weight} ${size}px/${line}px var(--font-${name === 'code' ? 'code' : 'ui'});`,
    ),
  ]
  return `/* Made by "npm run design" from ${DESIGN}. Do not edit. */\n:root {\n  color-scheme: light dark;\n${lines.map((line) => `  ${line}\n`).join('')}}\n`
}

// Runs inside OpenPencil, so it can use nothing from this file.
async function read() {
  const [collection] = await figma.variables.getLocalVariableCollectionsAsync()
  // OpenPencil may save the values in another order, so look them up by mode.
  const [light, dark] = ['light', 'dark'].map((name) => collection.modes.find((mode) => mode.name === name).modeId)
  const hex = ({ r, g, b, a = 1 }) =>
    `#${[r, g, b, ...(a < 1 ? [a] : [])].map((part) => Math.round(part * 255).toString(16).padStart(2, '0')).join('')}`
  const all = await figma.variables.getLocalVariablesAsync()
  const alias = all.find(({ valuesByMode }) => Object.values(valuesByMode).some((value) => value.type === 'VARIABLE_ALIAS'))
  if (alias) throw new Error(`Give "${alias.name}" its own value, not a link to another variable`)
  // OpenPencil keeps a light and a dark value for sizes and fonts too, but the CSS has one.
  const uneven = all.find(({ resolvedType, valuesByMode }) => resolvedType !== 'COLOR' && valuesByMode[light] !== valuesByMode[dark])
  if (uneven) throw new Error(`Give "${uneven.name}" the same value in light and dark`)
  const variables = all.map(({ name, resolvedType, valuesByMode }) => [
    name,
    resolvedType === 'COLOR' ? [hex(valuesByMode[light]), hex(valuesByMode[dark])] : valuesByMode[light],
  ])

  const ids = new Set(all.map(({ id }) => id))
  const linked = (colour) => colour.visible === false || ids.has(colour.boundVariables?.color?.id)
  const raw = []
  for (const page of figma.root.children) {
    for (const node of page.findAll(() => true)) {
      // Text can have more than one colour, and then it has no single list of fills.
      const fills = node.type === 'TEXT' ? node.getStyledTextSegments(['fills']).flatMap((part) => part.fills) : node.fills
      const paints = [...(fills ?? []), ...(node.strokes ?? [])].filter(({ type }) => type !== 'IMAGE')
      const shadows = (node.effects ?? []).filter(({ color }) => color)
      const links = Object.values(node.boundVariables ?? {}).flat()
      if (![...paints, ...shadows].every(linked) || !links.every(({ id }) => ids.has(id))) {
        raw.push(`${page.name}: ${node.parent.name} / ${node.name}`)
      }
    }
  }

  const rules = figma.root.children
    .find(({ name }) => name === 'Design system / Rules')
    .children[0].children.map(({ children }) => children.map(({ characters }) => characters))

  // After a variable changes, OpenPencil keeps the old colours and sizes on every page nobody opened. Setting a value
  // refreshes them, but only if it differs, so set another value first.
  const drawn = () =>
    JSON.stringify(
      figma.root.children.flatMap((page) =>
        page.findAll(() => true).map((node) => [
          ...[node.x, node.y, node.width, node.height].map(Math.round),
          ...[node.fills, node.strokes, node.effects, node.fontName, node.fontSize, node.lineHeight],
        ]),
      ),
    )
  const before = drawn()
  const other = { COLOR: { r: 0, g: 0, b: 0, a: 0.5 }, FLOAT: 1, STRING: 'Arial' }
  for (const variable of all) {
    for (const [mode, value] of Object.entries(variable.valuesByMode)) {
      variable.setValueForMode(mode, other[variable.resolvedType])
      variable.setValueForMode(mode, value)
    }
  }
  // Fonts and weights do not follow their variable, so link them again, part by part. Linking text inside a copy of a
  // component cuts it off from the component. So do the components first, and then only the copies still wrong.
  const find = (type) => figma.root.children.flatMap((page) => page.findAll((node) => node.type === type))
  const copies = new Set(find('INSTANCE').flatMap((copy) => copy.findAll(() => true).map(({ id }) => id)))
  const fonts = {}
  for (const text of find('TEXT').sort((one, two) => copies.has(one.id) - copies.has(two.id))) {
    for (const { start, end, fontName, boundVariables } of text.getStyledTextSegments(['fontName', 'boundVariables'])) {
      const links = ['fontFamily', 'fontWeight'].map((field) => [
        field,
        all.find(({ id }) => id === boundVariables[field]?.id),
      ])
      const key = links.map(([, variable]) => variable?.valuesByMode[light])
      if (copies.has(text.id) && fonts[key] === JSON.stringify(fontName)) continue
      for (const [field, variable] of links) if (variable) text.setRangeBoundVariable(start, end, field, variable)
      const now = text.getStyledTextSegments(['fontName']).find((part) => part.start <= start && start < part.end)
      fonts[key] ??= JSON.stringify(now?.fontName)
    }
  }
  return { variables, raw, rules, stale: drawn() !== before }
}

const SIZES = ['space', 'radius', 'control', 'icon', 'layout', 'border']

export function toTokens(variables) {
  const tokens = { color: {}, ...Object.fromEntries(SIZES.map((group) => [group, {}])), text: {}, weight: {}, font: {} }
  for (const [name, value] of variables) {
    const [, group, rest] = name.match(/^([a-z]+)-([a-z0-9-]+)$/) ?? []
    const [, step, part] = rest?.match(/^(.+)-(size|line|weight)$/) ?? []
    if (!Object.hasOwn(tokens, group) || (group === 'text' && !step)) {
      throw new Error(`Name the variable "${name}" like "color-text", "space-8" or "text-title-size"`)
    }
    if (group === 'font' && !Object.hasOwn(FALLBACK, rest)) throw new Error(`Add "${name}" to scripts/design.mjs first`)
    if (group === 'text') {
      tokens.text[step] = { ...tokens.text[step], [part]: value }
    } else {
      tokens[group][rest] = value
    }
  }
  const incomplete = Object.keys(tokens.text).find((step) => Object.keys(tokens.text[step]).length < 3)
  if (incomplete) throw new Error(`"text-${incomplete}" needs a size, a line and a weight`)
  return tokens
}

async function main() {
  // "npm exec" works the same in every shell and system. npm sets this path for its scripts.
  const npm = process.env.npm_execpath
  if (!npm) throw new Error('Run this with "npm run design"')
  const openpencil = (args, input = '') =>
    new Promise((resolve, reject) => {
      const command = [npm, 'exec', '--yes', '--ignore-scripts', `--package=${OPENPENCIL}`, '--', 'openpencil', ...args]
      // Without installed fonts, everyone gets the same pictures from the same web fonts.
      const options = { cwd: fileURLToPath(file('.')), env: { ...process.env, OPENPENCIL_FONT_DIRS: '' } }
      const child = execFile(process.execPath, command, options, (error, stdout, stderr) =>
        error ? reject(new Error(stderr || stdout || error.message)) : resolve(stdout),
      )
      child.stdin.end(input)
    })

  const temporary = await mkdtemp(join(tmpdir(), 'novifex-design-'))
  try {
    const fresh = join(temporary, 'fresh.fig')
    const answer = await openpencil(['eval', DESIGN, '--stdin', '--json', '-o', fresh], `${read}\nreturn read()`)
    const { variables, raw, rules, stale } = JSON.parse(answer)
    if (raw.length) throw new Error(`These use a raw colour or a deleted variable:\n${raw.join('\n')}`)

    const tokens = toTokens(variables)
    await writeFile(file('src/tokens.css'), toCss(tokens))
    const sections = rules.map(([title, ...items]) => `## ${title}\n\n${items.map((item) => `- ${item}\n`).join('')}`)
    await writeFile(
      file('design/rules.md'),
      `<!-- Made by "npm run design" from the Rules page in novifex.fig. Do not edit. -->\n\n# Design rules\n\n${sections.join('\n')}`,
    )
    // Four at a time, because each one loads the whole file.
    const pages = Object.entries(PAGES)
    const exportPages = async () => {
      for (let next; (next = pages.shift()); ) {
        const [name, page] = next
        await openpencil(['export', fresh, '--page', page, '--font-policy', 'strict', '-o', `design/previews/${name}.png`])
      }
    }
    await Promise.all([exportPages(), exportPages(), exportPages(), exportPages()])
    if (stale) {
      await copyFile(fresh, file(DESIGN))
      console.log(`Refreshed old colours and sizes in ${DESIGN}. If it is open in OpenPencil, open it again.`)
    }
    // Last, because the tests take its hash as proof that everything above was written.
    const json = JSON.stringify({ design: await hashDesign(), ...tokens }, null, 2)
    await writeFile(file('design/tokens.json'), `${json.replace(/\[\s+("#\w+"),\s+("#\w+")\s+\]/g, '[$1, $2]')}\n`)
  } finally {
    await rm(temporary, { recursive: true })
  }
}

// realpath: Node resolves links in import.meta.url, but not in argv.
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) await main()
