import assert from 'node:assert/strict'
import { test } from 'node:test'
import { finder } from '../src/design/again.js'

/** An element of a page: `is` are selectors that lead to it, beside its tag. */
function element(tag, is, words, inside = []) {
  const own = { localName: tag, is: [tag, ...is], own: words, inside, contains: (other) => other === own || inside.some((one) => one.contains(other)) }
  for (const one of inside) one.parentElement = own
  return own
}
const wordsOf = (one) => [one.own, ...one.inside.map(wordsOf)].filter(Boolean).join(' ')
const flat = (one) => [one, ...one.inside.flatMap(flat)]
const inPage = (body, make = finder) => make((selector) => flat(body).filter(({ is }) => is.includes(selector)), wordsOf)
const body = (...inside) => element('body', [], '', inside)
const found = (page, old) => {
  const one = inPage(page).find(old)
  return one && wordsOf(one)
}

const button = { selector: 'main > button.send', tag: 'button', text: 'Send', row: '' }
const pears = { selector: 'li:nth-of-type(2)', tag: 'li', text: 'Pears', row: '' }

test('what was picked is found in the next version of the page', () => {
  assert.equal(found(body(element('button', ['main > button.send'], 'Send')), button), 'Send')
  // Its words are new. The class still says which one it is.
  assert.equal(found(body(element('button', ['main > button.send'], 'Send now')), button), 'Send now')
  // It moved.
  assert.equal(found(body(element('button', [], 'Cancel'), element('button', [], 'Send')), button), 'Send')
  assert.equal(found(body(element('li', [], 'Pears'), element('li', ['li:nth-of-type(2)'], 'Apples')), pears), 'Pears')
})

test('rather nothing than something else', () => {
  assert.equal(found(body(), button), null)
  assert.equal(found(body(element('li', [], 'Figs'), element('li', ['li:nth-of-type(2)'], 'Apples')), pears), null, 'the second row is another one now')
  assert.equal(found(body(element('button', [], 'Send'), element('button', [], 'Send')), button), null, 'nobody knows which')
  assert.equal(found(body(element('button', ['main > button.send'], 'Save'), element('button', ['main > button.send'], 'Close')), button), null)
})

/** A list of people, each with the same buttons in a box of their own. */
const people = (...names) => body(element('ul', [], '', names.map((name, n) => {
  const place = `li:nth-of-type(${n + 1})`
  return element('li', [place], '', [element('span', [], name), element('div', [], '', [element('button', [`${place} > div > button.edit`], 'Edit'), element('button', [`${place} > div > button.drop`], 'Remove'), element('i', [`${place} > div > i`], '')])])
})))
const pick = (page, selector) => {
  const [one] = flat(page).filter(({ is }) => is.includes(selector))
  return { selector, tag: one.localName, text: wordsOf(one), row: inPage(page).row(one) }
}
const nameAt = (page, old) => {
  let one = inPage(page).find(old)
  while (one && one.localName !== 'li') one = one.parentElement
  return one && one.inside[0].own
}

test('a button in a list is found by its row, not by its place', () => {
  const old = people('Kim', 'Lee', 'Park')
  for (const kind of ['button.drop', 'i']) {
    const lee = pick(old, `li:nth-of-type(2) > div > ${kind}`)
    assert.equal(lee.row, 'Lee Edit Remove')
    assert.equal(nameAt(old, lee), 'Lee')
    assert.equal(nameAt(people('Choi', 'Kim', 'Lee', 'Park'), lee), 'Lee', 'somebody came on top')
    assert.equal(nameAt(people('Kim', 'Park'), lee), null, 'the row is gone')
    assert.equal(nameAt(people('Kim'), lee), null, 'only another row is left')
    assert.equal(nameAt(people('Lee'), lee), 'Lee', 'only this row is left')
  }
  // Rows that say the same can only be told apart by their place.
  const twins = people('Lee', 'Lee')
  assert.equal(inPage(twins).find(pick(twins, 'li:nth-of-type(2) > div > button.drop')).is[1], 'li:nth-of-type(2) > div > button.drop')
})

test('a pin stays where its comment has changed something', () => {
  const pin = (page, selector) => ({ ...pick(page, selector), others: inPage(page).others(flat(page).find(({ is }) => is.includes(selector))) })
  const stays = (page, old) => {
    const one = inPage(page).stay(old)
    return one && wordsOf(one)
  }
  const list = (...names) => body(...names.map((name, n) => element('li', [`li:nth-of-type(${n + 1})`], name)))
  const second = pin(list('Apples', 'Pears', 'Figs'), 'li:nth-of-type(2)')
  assert.deepEqual(second.others, ['Apples', 'Figs'])
  assert.equal(found(list('Apples', 'Ripe pears', 'Figs'), second), null, 'control: nobody is told that this is the same')
  assert.equal(stays(list('Apples', 'Ripe pears', 'Figs'), second), 'Ripe pears')
  assert.equal(stays(list('Figs', 'Apples', 'Pears'), second), 'Pears', 'it moved')
  assert.equal(stays(list('Apples', 'Figs'), second), null, 'it is gone, and another one moved up')
  assert.equal(stays(list('Apples'), second), null)
})

test('a selector that is none finds by the words', () => {
  const page = body(element('p', ['p.a'], 'One'), element('p', ['p.b'], 'Two'))
  const all = (selector) => {
    if (selector.endsWith(':nth-')) throw SyntaxError(selector)
    return flat(page).filter(({ is }) => is.includes(selector))
  }
  const old = { selector: 'p:nth-', tag: 'p', text: 'Two', row: '' }
  assert.equal(finder(all, wordsOf).find(old).own, 'Two')
  assert.equal(finder(all, wordsOf).stay({ ...old, text: 'Three', others: [] }), null)
})

test('it can be sent into a page as text', () => {
  const page = people('Kim', 'Lee')
  const sent = inPage(page, Function(`return ${finder}`)())
  assert.equal(sent.find(pick(page, 'li:nth-of-type(1) > div > button.edit')).own, 'Edit')
})
