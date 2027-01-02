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
  const rule = (name) => new RegExp(`${name} ([^;"]*)`).exec(html)?.[1].split(' ')
  assert.deepEqual(rule('default-src'), ["'none'"])
  // Only our own files run. The canvas needs WebAssembly, which cannot start other scripts.
  assert.deepEqual(rule('script-src'), ["'self'", "'wasm-unsafe-eval'"])
  // Nothing is fetched from the web. These two addresses are the way to our own Rust code.
  assert.deepEqual(rule('connect-src'), ["'self'", 'ipc:', 'http://ipc.localhost'])
  assert.deepEqual(rule('frame-src'), ["'self'"])
  // A film or a sound is only what the page itself has put together, see files/media.js.
  assert.deepEqual(rule('media-src'), ['blob:'])
})

test('the screens and the engine speak the same version', async () => {
  const number = async (path, sign) => sign.exec(await readFile(file(path), 'utf8'))[1]
  assert.equal(await number('src/engine.js', /VERSION = (\d+)/), await number('src-tauri/wire/src/lib.rs', /VERSION: u32 = (\d+)/))
})
