// Writes src/tokens.css and the variables in the design file from design/tokens.json.
import { realpathSync } from 'node:fs'
import { readFile, writeFile } from 'node:fs/promises'
import { pathToFileURL } from 'node:url'

const file = (path) => new URL(`../${path}`, import.meta.url)
export const DESIGN = 'design/novifex.pen'
export const tokens = JSON.parse(await readFile(file('design/tokens.json'), 'utf8'))

const numbers = Object.entries({
  space: tokens.space,
  radius: tokens.radius,
  control: tokens.control,
  icon: tokens.icon,
  layout: tokens.layout,
  border: tokens.border,
}).flatMap(([group, values]) => Object.entries(values).map(([name, value]) => [`${group}-${name}`, value]))

export function toCss() {
  const lines = [
    ...Object.entries(tokens.color).map(([name, [light, dark]]) => `--color-${name}: light-dark(${light}, ${dark});`),
    ...numbers.map(([name, value]) => `--${name}: ${value}px;`),
    ...Object.entries(tokens.raw).map(([name, value]) => `--${name}: ${value};`),
    ...Object.entries(tokens.weight).map(([name, value]) => `--weight-${name}: ${value};`),
    ...Object.entries(tokens.font).map(([name, value]) => `--font-${name}: ${value};`),
    ...Object.entries(tokens.text).map(
      ([name, { size, line, weight, font = 'ui' }]) => `--text-${name}: ${weight} ${size}px/${line}px var(--font-${font});`,
    ),
  ]
  return `/* Made by "npm run tokens" from design/tokens.json. Do not edit. */\n:root {\n  color-scheme: light dark;\n${lines.map((line) => `  ${line}\n`).join('')}}\n`
}

export function toVariables() {
  const variables = {}
  for (const [name, [light, dark]] of Object.entries(tokens.color)) {
    variables[`color-${name}`] = {
      type: 'color',
      value: [
        { value: light, theme: { mode: 'light' } },
        { value: dark, theme: { mode: 'dark' } },
      ],
    }
  }
  for (const [name, value] of numbers) variables[name] = { type: 'number', value }
  for (const [name, { size, line }] of Object.entries(tokens.text)) {
    variables[`text-${name}-size`] = { type: 'number', value: size }
    // A .pen line height is a multiple of the font size, not pixels.
    variables[`text-${name}-line`] = { type: 'number', value: line / size }
  }
  for (const [name, value] of Object.entries(tokens.weight)) {
    variables[`weight-${name}`] = { type: 'string', value: String(value) }
  }
  variables['font-ui'] = { type: 'string', value: 'Pretendard' }
  return { themes: { mode: ['light', 'dark'] }, variables }
}

// realpath: Node resolves links in import.meta.url, but not in argv.
if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  await writeFile(file('src/tokens.css'), toCss())
  const design = JSON.parse(await readFile(file(DESIGN), 'utf8'))
  await writeFile(file(DESIGN), `${JSON.stringify({ ...design, ...toVariables() }, null, 2)}\n`)
}
