// Collects the licences of everything that ships with the app into src-tauri/target/licenses.txt. The installer carries
// that file, because most of these licences ask for it.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const texts = (folder) =>
  !existsSync(folder) ? [] : readdirSync(folder, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(file.name))
    .map((file) => readFileSync(join(folder, file.name), 'utf8').trim())

const lock = JSON.parse(readFileSync('package-lock.json', 'utf8'))
const packages = Object.entries(lock.packages)
  .filter(([path, { dev, optional }]) => path && !dev && !optional)
  .map(([path, { version, license }]) => ({ name: path.split('node_modules/').at(-1), version, license, texts: texts(path) }))

const metadata = JSON.parse(execFileSync(
  'cargo',
  ['metadata', '--locked', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-msvc', '--manifest-path', 'src-tauri/Cargo.toml'],
  { maxBuffer: 1 << 28 },
))
const crates = metadata.packages
  .filter(({ source }) => source)
  .map(({ name, version, license, manifest_path }) => ({ name, version, license, texts: texts(dirname(manifest_path)) }))

// Many share the same text, word for word.
const byText = new Map()
for (const { name, version, license, texts: found } of [...packages, ...crates]) {
  const text = found.join('\n\n') || `(The package names its licence but carries no text: ${license})`
  if (!byText.has(text)) byText.set(text, new Set())
  byText.get(text).add(`${name} ${version} (${license})`)
}
const parts = [...byText].map(([text, names]) => `${[...names].join('\n')}\n\n${text}`)
mkdirSync('src-tauri/target', { recursive: true })
writeFileSync('src-tauri/target/licenses.txt', `Novifex contains these works of others.\n\n${parts.join(`\n\n${'-'.repeat(80)}\n\n`)}\n`)
console.log(`${packages.length} packages, ${crates.length} crates, ${byText.size} texts`)
