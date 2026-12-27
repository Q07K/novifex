// Writes src/ui/icons.js: the Lucide icons that the app uses, with rounder corners.
// Run "npm run icons" after an icon is first imported or Lucide changes.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join as path, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import * as lucide from 'lucide-vue-next'
import { join } from './icon-join.mjs'
import { corners } from './icon-round.mjs'

/** How many times the radius of a corner grows. */
const ROUNDNESS = 2
const src = fileURLToPath(new URL('../src/', import.meta.url))
export const file = path(src, 'ui/icons.js')

/** The code of the app, without the file written here. */
export const sources = () => readdirSync(src, { recursive: true })
  .filter((name) => /\.(js|vue)$/.test(name) && path(src, name) !== file)
  .sort()
  .map((name) => ({ name: relative(src, path(src, name)), text: readFileSync(path(src, name), 'utf8') }))

/** The names that the app imports from ui/icons.js. */
export function used() {
  const names = sources().flatMap(({ name, text }) => [...text.matchAll(/import\s*\{([^}]*)\}\s*from\s*'(\.[^']*)'/g)]
    .filter(([, , from]) => resolve(src, name, '..', from) === file)
    .flatMap(([, list]) => list.split(',').map((one) => one.trim().split(/\s+as\s+/)[0]).filter(Boolean)))
  return [...new Set(names)].sort()
}

/** Lucide's own name and drawing of an icon. */
export function drawing(name) {
  if (!lucide[name]) throw Error(`Lucide has no icon ${name}`)
  return lucide[name]({}, { slots: {}, attrs: {} }).props
}

function rounded(name) {
  const { iconNode } = drawing(name)
  const out = join(iconNode, corners(iconNode, ROUNDNESS))
  if (out.missed.length || /NaN|Infinity/.test(JSON.stringify(out))) throw Error(`${name} could not be rounded`)
  return [...out]
}

/** The text of src/ui/icons.js. */
export function built() {
  const license = readFileSync(new URL('../node_modules/lucide-vue-next/LICENSE', import.meta.url), 'utf8')
  const icons = used().map((name) => `export const ${name} = createLucideIcon('${drawing(name).name}', ${JSON.stringify(rounded(name))})`)
  return `// Made by scripts/icons.mjs. Do not edit: run "npm run icons".
// The shapes are Lucide's, with corners ${ROUNDNESS} times as round. Lucide's license:
/*
${license.replaceAll('\r\n', '\n').trim()}
*/
import { createLucideIcon } from 'lucide-vue-next'

${icons.join('\n')}
`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) writeFileSync(file, built())
