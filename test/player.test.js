// Films and sounds in the tab of the files. A browser without the codecs of films can play a wave file, too.
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, before, describe, test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'
import { build } from 'vite'
import { serve } from '../scripts/scenes.mjs'

const edge = [...['ProgramFiles(x86)', 'ProgramFiles'].map((root) => join(process.env[root] ?? '', 'Microsoft/Edge/Application/msedge.exe')), chromium.executablePath()].find(existsSync)

/** Silence, 8 bit at 8000 Hz. */
function wave(seconds) {
  const bytes = Buffer.alloc(44 + 8000 * seconds, 128)
  bytes.write('RIFF')
  bytes.writeUInt32LE(bytes.length - 8, 4)
  bytes.write('WAVEfmt ', 8)
  for (const [at, value, size] of [[16, 16, 4], [20, 1, 2], [22, 1, 2], [24, 8000, 4], [28, 8000, 4], [32, 1, 2], [34, 8, 2]]) bytes.writeUIntLE(value, at, size)
  bytes.write('data', 36)
  bytes.writeUInt32LE(8000 * seconds, 40)
  return bytes
}

describe('films and sounds', { skip: !edge && 'NOT CHECKED: needs Microsoft Edge', timeout: 120_000 }, () => {
  let folder, browser
  before(async () => {
    folder = await mkdtemp(join(tmpdir(), 'novifex-player-'))
    const file = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url))
    await build({ configFile: file('vite.config.js'), root: file('src'), logLevel: 'error', build: { outDir: folder, emptyOutDir: true } })
    browser = await chromium.launch({ executablePath: edge, args: ['--autoplay-policy=user-gesture-required'] })
  })
  after(async () => {
    await browser?.close()
    await rm(folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 })
  })

  async function show(t, film) {
    const server = await serve(folder, { film, at: { pane: 'files', folder: 'C:/work/shop', path: 'a.wav' } })
    t.after(() => server.close())
    const page = await browser.newPage({ locale: 'ko' })
    t.after(() => page.close())
    page.setDefaultTimeout(15_000)
    await page.goto(server.url)
    return page
  }
  const now = (page) => page.locator('video').evaluate((film) => film.currentTime)

  test('a sound of several pieces plays, stops and goes where one wants', async (t) => {
    const page = await show(t, { bytes: wave(60), kind: 'audio/wav' })
    const way = page.getByRole('slider', { name: '재생 위치' })
    await page.getByText('1:00', { exact: true }).waitFor()
    assert.equal(await now(page), 0, 'it does not start by itself')
    await page.getByRole('button', { name: '재생', exact: true }).click()
    await page.waitForFunction(() => document.querySelector('video').currentTime > 0.2)
    await page.getByRole('button', { name: '멈춤' }).click()
    const before = await now(page)
    await way.press('ArrowRight')
    assert.ok(Math.abs((await now(page)) - before - 5) < 0.3)
    assert.equal(await way.getAttribute('aria-valuetext'), '1:00 중 0:05')
    await way.fill('30')
    assert.equal(await now(page), 30)
    await page.getByRole('button', { name: '소리 끄기' }).click()
    assert.equal(await page.locator('video').evaluate((film) => film.muted), true)
    assert.equal(await page.getByRole('slider', { name: '소리 크기' }).inputValue(), '0')
  })

  test('what cannot be played says so', async (t) => {
    const broken = await show(t, { bytes: Buffer.from('OggS and nothing else'), kind: 'audio/ogg' })
    await broken.getByRole('heading', { name: '여기서 틀 수 없는 파일입니다' }).waitFor()
    const large = await show(t, { bytes: wave(1), kind: 'audio/wav', size: 2 ** 30 })
    await large.getByText('500 MB까지 틀 수 있습니다').waitFor()
    const turned = await show(t, { bytes: wave(1), kind: 'audio/wav', size: 9000 })
    await turned.getByText('읽는 동안 파일이 바뀌었습니다.').waitFor()
    await turned.getByRole('button', { name: '다시 시도' }).waitFor()
  })
})
