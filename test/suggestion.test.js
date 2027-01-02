// The guess at the next message, faint in the empty message box.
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

describe('the suggestion for the next message', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 120_000 }, () => {
  let folder, browser
  before(async () => {
    folder = await mkdtemp(join(tmpdir(), 'novifex-suggestion-'))
    const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
    await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
    browser = await chromium.launch({ executablePath: edge })
  })
  after(async () => {
    await browser?.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
  })

  const { suggestion } = SCENES.find(({ name }) => name === 'a suggestion')
  async function show(t, more = {}) {
    const scene = { ...structuredClone(SCENES.find(({ name }) => name === 'a suggestion')), ...more }
    const server = await serve(folder, scene)
    t.after(() => server.close())
    const page = await browser.newPage({ locale: 'ko' })
    t.after(() => page.close())
    page.setDefaultTimeout(15_000)
    const sent = []
    page.on('request', (request) => request.url().endsWith('/engine/orders') && sent.push(request.postDataJSON().do))
    await page.goto(server.url)
    await page.getByRole('treeitem', { name: scene.cards[0].title }).click()
    const box = page.getByRole('textbox', { name: '메시지' })
    await box.waitFor()
    return { page, box, sent: (name) => sent.filter((order) => order.chat?.[name]), scene }
  }
  const usual = '메시지를 적어 주세요'
  const hint = async (box, text) => {
    for (let n = 0; n < 100 && (await box.getAttribute('placeholder')) !== text; n++) await new Promise((done) => setTimeout(done, 20))
    assert.equal(await box.getAttribute('placeholder'), text)
  }
  const hasFocus = (box) => box.evaluate((area) => area === document.activeElement)

  test('Tab puts it into the box and sends nothing', async (t) => {
    const { page, box, sent } = await show(t)
    await hint(box, suggestion)
    assert.equal(await box.inputValue(), '')
    await box.focus()
    // Without a message, Enter does nothing.
    await page.keyboard.press('Enter')
    assert.equal(await box.inputValue(), '')
    await page.keyboard.press('Tab')
    assert.equal(await box.inputValue(), suggestion)
    assert.equal(await hasFocus(box), true)
    // The person goes on writing at its end.
    await page.keyboard.type('요')
    assert.equal(await box.inputValue(), `${suggestion}요`)
    assert.equal(sent('send').length, 0)
    // The next Tab goes on to the next thing, as always.
    await page.keyboard.press('Tab')
    assert.equal(await hasFocus(box), false)
    await box.focus()
    await page.keyboard.press('Enter')
    await page.waitForFunction(() => !document.querySelector('textarea').value)
    assert.equal(sent('send')[0].chat.send.text.startsWith(`${suggestion}요`), true)
  })

  test('typing takes its place, and Shift+Tab leaves the box', async (t) => {
    const { page, box } = await show(t)
    await hint(box, suggestion)
    await box.focus()
    await page.keyboard.press('Shift+Tab')
    assert.deepEqual([await box.inputValue(), await hasFocus(box)], ['', false])
    await box.focus()
    await page.keyboard.type('다른 말')
    assert.equal(await page.getByTitle('Tab을 누르면 제안이 입력칸에 들어갑니다').count(), 0)
    await page.keyboard.press('Tab')
    assert.deepEqual([await box.inputValue(), await hasFocus(box)], ['다른 말', false])
  })

  test('a click on the hint works, too', async (t) => {
    const { page, box } = await show(t)
    await page.getByTitle('Tab을 누르면 제안이 입력칸에 들어갑니다').click()
    assert.deepEqual([await box.inputValue(), await hasFocus(box)], [suggestion, true])
  })

  test('it is gone while the chat works and where the person turned it off', async (t) => {
    const scene = SCENES.find(({ name }) => name === 'a suggestion')
    const [card] = scene.cards
    const working = { ...card, state: 'writing' }
    const busy = await show(t, { cards: [working, ...scene.cards.slice(1)], views: { me: { ...scene.views.me, card: working } } })
    await busy.page.waitForTimeout(300)
    assert.notEqual(await busy.box.getAttribute('placeholder'), suggestion)
    const off = await show(t, { settings: {} })
    await off.page.waitForTimeout(300)
    await hint(off.box, usual)
    await off.box.focus()
    await off.page.keyboard.press('Tab')
    assert.equal(await off.box.inputValue(), '')
  })

  test('the settings of the project turn it on', async (t) => {
    const { page, scene } = await show(t, { settings: {} })
    await page.getByRole('treeitem', { name: 'shop' }).first().click({ button: 'right' })
    await page.getByRole('menuitem', { name: '프로젝트 설정' }).click()
    const check = page.getByRole('checkbox', { name: '다음 메시지 제안' })
    assert.equal(await check.isChecked(), false)
    await check.check()
    const written = page.waitForRequest((request) => request.url().endsWith('/engine/orders') && request.postDataJSON().do.settings?.write)
    await page.getByRole('button', { name: '저장' }).click()
    const { projects } = (await written).postDataJSON().do.settings.write.values
    assert.deepEqual(Object.values(projects).map(({ folder, suggest }) => [folder, suggest]), [[scene.cards[0].folder, true]])
  })
})
