import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import { windowOptions } from '../src/window-options.js'

test('pages run isolated from Node.js', () => {
  assert.deepEqual(windowOptions.webPreferences, {
    contextIsolation: true,
    nodeIntegration: false,
    sandbox: true,
    webSecurity: true,
  })
})

test('the page blocks every source it does not need', async () => {
  const html = await readFile(new URL('../src/index.html', import.meta.url), 'utf8')
  assert.match(html, /default-src 'none'/)
  assert.doesNotMatch(html, /unsafe-|https?:/)
})
