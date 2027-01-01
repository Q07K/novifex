// The window that shows a picture of the chat large.
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, describe, test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'
import { build } from 'vite'
import { SCENES, serve } from '../scripts/scenes.mjs'

const edge = [...['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')), chromium.executablePath()].find(existsSync)

describe('the large view of a picture', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 120_000 }, () => {
  let folder, browser
  before(async () => {
    folder = await mkdtemp(join(tmpdir(), 'novifex-look-'))
    const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
    await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
    browser = await chromium.launch({ executablePath: edge })
  })
  after(async () => {
    await browser?.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
  })

  /** Opens a picture of this size, in a window of 1600 × 1000. */
  async function show(t, width, height) {
    const page = await browser.newPage({ locale: 'ko', viewport: { width: 1600, height: 1000 } })
    t.after(() => page.close())
    page.setDefaultTimeout(15_000)
    const url = await page.evaluate(([width, height]) => Object.assign(document.createElement('canvas'), { width, height }).toDataURL(), [width, height])
    const scene = structuredClone(SCENES.find((one) => one.views?.me && one.cards[0].state === 'idle'))
    scene.views.me.items.at(-1).what = { replied: { text: `![a.png](${url})`, thinking: '', calls: [] } }
    const server = await serve(folder, scene)
    t.after(() => server.close())
    await page.goto(server.url)
    await page.getByRole('treeitem', { name: scene.cards[0].title }).click()
    await page.getByRole('button', { name: '크게 보기: a.png' }).click()
    await page.getByRole('dialog', { name: 'a.png' }).waitFor()
    return page
  }
  const boxes = (page) => page.getByRole('dialog').evaluate((dialog) => {
    const box = (element) => (({ left, top, width, height }) => ({ left, top, width, height }))(element.getBoundingClientRect())
    return { dialog: box(dialog), room: box(dialog.querySelector('.room')), picture: box(dialog.querySelector('img')), larger: box(dialog.querySelector('[aria-label="더 크게"]')) }
  })
  const near = (a, b, what) => assert.ok(Math.abs(a - b) < 1, `${what}: ${a}, not ${b}`)

  test('the window is as large as the picture, and never under the buttons of the app', async (t) => {
    for (const [width, height, room, picture] of [[1200, 630, [1200, 630], [1200, 630]], [900, 2400, [560, 872], [327, 872]], [64, 64, [560, 240], [64, 64]]]) {
      const now = await boxes(await show(t, width, height))
      for (const [is, wanted] of [[now.room, room], [now.picture, picture]]) (near(is.width, wanted[0], `width of ${width} × ${height}`), near(is.height, wanted[1], `height of ${width} × ${height}`))
      assert.ok(now.dialog.top >= 40)
      near(now.dialog.width, now.room.width, 'the words above do not make it wider')
    }
  })

  test('the buttons stay under the mouse from the second click on', async (t) => {
    const page = await show(t, 1200, 630)
    const larger = page.getByRole('button', { name: '더 크게' })
    await larger.click()
    const first = await boxes(page)
    await larger.click()
    const second = await boxes(page)
    assert.deepEqual(second.larger, first.larger)
    near(second.picture.width, 1200 * 1.25 ** 2, 'picture')
    await page.getByRole('button', { name: '156%' }).click()
    near((await boxes(page)).room.width, 1200, 'all of it again')
  })

  test('what is under the mouse stays there', async (t) => {
    const page = await show(t, 1200, 630)
    await page.keyboard.press('+')
    await page.keyboard.press('+')
    const part = ({ picture }) => (700 - picture.left) / picture.width
    const before = part(await boxes(page))
    await page.mouse.move(700, 500)
    await page.keyboard.down('Control')
    await page.mouse.wheel(0, -100)
    await page.keyboard.up('Control')
    await page.getByRole('button', { name: '195%' }).waitFor()
    assert.ok(Math.abs(part(await boxes(page)) - before) < 0.002)
  })

  test('the cross, Esc and a click beside it close it', async (t) => {
    const page = await show(t, 1200, 630)
    const window = page.getByRole('dialog', { name: 'a.png' })
    for (const close of [() => window.getByRole('button', { name: '닫기' }).click(), () => page.keyboard.press('Escape'), () => page.mouse.click(10, 500)]) {
      await close()
      await window.waitFor({ state: 'detached' })
      await page.getByRole('button', { name: '크게 보기: a.png' }).first().click()
      await window.waitFor()
    }
  })
})
