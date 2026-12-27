import assert from 'node:assert/strict'
import { test } from 'node:test'
import { describe, toHex, weight } from '../src/design/describe.js'

const element = (text) => ({
  mark: 3,
  selector: 'main > section.orders > button.primary',
  tag: '<button class="primary" type="button">',
  text,
  styles: { color: 'rgb(255, 255, 255)', 'background-color': 'rgb(11, 107, 80)', 'font-family': '"Segoe UI", sans-serif', padding: '0px 12px', margin: '0px', border: '0px none rgb(255, 255, 255)', display: 'flex' },
  box: { width: 120, height: 32 },
})

test('an element is a few lines with what matters', () => {
  assert.equal(
    describe([element('Send')]),
    'main > section.orders > button.primary\n<button class="primary" type="button">\ntext: Send\nstyles: color: #ffffff; background-color: #0b6b50; font-family: "Segoe UI"; padding: 0px 12px; display: flex\nsize: 120 x 32 px',
  )
})

test('never more than 300 tokens, also in Korean and with six elements', () => {
  for (const count of [1, 2, 6])
    for (const text of ['a'.repeat(200), '주문 목록을 봅니다 '.repeat(20).slice(0, 200)]) {
      const said = describe(Array(count).fill(element(text)))
      assert.ok(weight(said) <= 300, `${count}: ${weight(said)}`)
      assert.equal(said.match(/button\.primary/g).length >= count, true)
    }
})

test('colours as people write them', () => {
  assert.deepEqual(['rgb(255, 0, 10)', 'rgba(0, 0, 0, 0)', 'rgba(1, 2, 3, 0.5)', 'color(srgb 1 1 1)'].map(toHex), ['#ff000a', '', 'rgba(1, 2, 3, 0.5)', 'color(srgb 1 1 1)'])
})
