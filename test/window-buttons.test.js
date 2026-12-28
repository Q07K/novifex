// The buttons and the menu of a window where the page draws them alone, as on Linux and macOS.
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { webkit } from 'playwright-core'
import { build } from 'vite'
import { SCENES, serve } from '../scripts/scenes.mjs'

const lacking = !existsSync(webkit.executablePath()) && 'NOT CHECKED: needs WebKit, get it with "npx playwright-core install webkit"'

/** Stands for the app around the page. */
function app() {
  window.asked = []
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => 1,
    invoke(name, { act } = {}) {
      if (name === 'window_do') window.asked.push(act)
      return name === 'window_frame' ? Promise.resolve({ over: null, down: null, maximized: true }) : new Promise(() => {})
    },
  }
}

test('the page draws the buttons and the menu of its window', { skip: process.env.BOTH_ENGINES !== '1' && lacking, timeout: 120_000 }, async (t) => {
  const folder = await mkdtemp(join(tmpdir(), 'novifex-window-'))
  t.after(() => rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }))
  const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
  await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
  const server = await serve(folder, SCENES[0])
  t.after(() => server.close())
  const browser = await webkit.launch()
  t.after(() => browser.close())
  const page = await browser.newPage({ locale: 'en', userAgent: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15' })
  await page.addInitScript(app)
  await page.goto(server.url)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const looks = () => page.$$eval('.window button', (all) => all.map(({ classList }) => ['over', 'down'].filter((name) => classList.contains(name)).join(' ')))

  await button('Minimize').hover()
  assert.deepEqual(await looks(), ['over', '', ''])
  await button('Close').hover()
  await page.mouse.down()
  assert.deepEqual(await looks(), ['', '', 'over down'])
  await page.mouse.move(300, 300)
  await page.mouse.up()
  assert.deepEqual(await looks(), ['', '', ''])
  await button('Minimize').click()
  assert.deepEqual(await page.evaluate(() => window.asked), ['minimize'])
  assert.deepEqual(await looks(), ['', '', ''])

  // Linux tells it when the button goes down. A menu that opened then would close as soon as the button comes up.
  const menu = page.getByRole('menu', { name: 'Window' })
  const right = (name, buttons) => page.evaluate(([name, buttons]) => document.querySelector('.app').dispatchEvent(new MouseEvent(name, { bubbles: true, cancelable: true, button: 2, buttons, clientX: 600, clientY: 20 })), [name, buttons])
  await right('contextmenu', 2)
  await page.waitForTimeout(100)
  assert.equal(await menu.isVisible(), false)
  await right('pointerup', 0)
  await menu.waitFor()
  assert.deepEqual(await menu.getByRole('menuitem').allTextContents(), ['Minimize', 'Restore', 'Close'])
  await menu.getByRole('menuitem', { name: 'Restore' }).click()
  assert.deepEqual(await page.evaluate(() => window.asked), ['minimize', 'maximize'])
  assert.equal(await menu.isVisible(), false)
})
