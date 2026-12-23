import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'

const file = (path) => new URL(`../${path}`, import.meta.url)

test('the page is given no way to call Rust', async () => {
  const { app } = JSON.parse(await readFile(file('src-tauri/tauri.conf.json'), 'utf8'))
  // main.rs creates the window, so its navigation rules always apply.
  assert.deepEqual(app, { windows: [] })
  // Tauri grants every capability file it finds in this folder.
  assert.equal(existsSync(file('src-tauri/capabilities')), false)
})

test('the page blocks every source it does not need', async () => {
  const html = await readFile(file('src/index.html'), 'utf8')
  assert.match(html, /default-src 'none'/)
  assert.doesNotMatch(html, /unsafe-|https?:/)
})
