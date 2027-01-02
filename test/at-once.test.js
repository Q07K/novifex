// How many requests a server gets at the same time: a chat that waits says so and leads to the number, and whoever connects
// a server that takes several sees it.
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

describe('requests at the same time', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 120_000 }, () => {
  let folder, browser
  before(async () => {
    folder = await mkdtemp(join(tmpdir(), 'novifex-at-once-'))
    const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
    await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
    browser = await chromium.launch({ executablePath: edge })
  })
  after(async () => {
    await browser?.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
  })

  async function show(t, name, more = {}) {
    const server = await serve(folder, { ...structuredClone(SCENES.find((scene) => scene.name === name)), ...more })
    t.after(() => server.close())
    const page = await browser.newPage({ locale: 'ko' })
    t.after(() => page.close())
    page.setDefaultTimeout(15_000)
    await page.goto(server.url)
    return page
  }
  const field = (page) => page.getByLabel('동시에 보내는 요청')
  const hasFocus = (page) => field(page).evaluate((input) => new Promise((done) => setTimeout(() => done(input === document.activeElement), 200)))

  test('a chat that waits leads to the number of its server', async (t) => {
    const other = { address: 'http://127.0.0.1:9000/v1', model: 'other' }
    const server = { address: 'http://127.0.0.1:8000/v1', model: 'qwen3-coder-30b' }
    const page = await show(t, 'waiting in line', { settings: { servers: [other, server] } })
    const chat = page.getByRole('treeitem', { name: '로그인 만료 고치기' })
    await chat.click()
    await page.getByRole('button', { name: '한 번에 1개씩 보냄 · 바꾸기' }).click()
    await field(page).first().waitFor()
    assert.equal(await field(page).count(), 1, 'only the form of this server is open')
    assert.ok(await hasFocus(page))
    await field(page).fill('3')

    // The form is still open in its tab, with what was typed.
    await chat.click()
    await page.getByRole('button', { name: '한 번에 1개씩 보냄 · 바꾸기' }).click()
    assert.ok(await hasFocus(page))
    assert.equal(await field(page).inputValue(), '3')
    await page.getByRole('button', { name: '저장', exact: true }).click()
    await page.getByRole('cell', { name: '3 (직접 정함)' }).waitFor()

    await chat.click()
    await page.getByRole('button', { name: '한 번에 3개씩 보냄 · 바꾸기' }).waitFor()
  })

  test('a chat that does not wait says nothing about it', async (t) => {
    const page = await show(t, 'reading')
    await page.getByRole('treeitem', { name: '로그인 만료 고치기' }).click()
    await page.locator('.at-work .now').getByText('읽는 중').waitFor()
    assert.equal(await page.getByRole('button', { name: '바꾸기' }).count(), 0)
  })

  test('connecting a server that takes several shows the number and keeps it', async (t) => {
    const page = await show(t, 'a server found')
    await page.getByRole('button', { name: '새 채팅' }).first().click()
    await page.getByRole('button', { name: '확인하고 쓰기' }).click()
    assert.equal(await field(page).getAttribute('placeholder'), '1')
    await page.getByText('서버는 4개까지 받습니다.').waitFor()
    await field(page).fill('0')
    await page.getByRole('button', { name: '이 모델 쓰기' }).click()
    await page.getByText('1부터 64까지의 정수를 넣으세요.').waitFor()
    await field(page).fill('2')
    await page.getByRole('button', { name: '이 모델 쓰기' }).click()
    await field(page).waitFor({ state: 'detached' })
    await page.getByRole('button', { name: '설정', exact: true }).click()
    await page.getByRole('cell', { name: '2 (직접 정함)' }).waitFor()
  })
})
