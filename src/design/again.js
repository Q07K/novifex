/**
 * Finds what was picked in an older page in the new one. It runs inside of pages (inside.js, ../browser/page.js), so it uses
 * no names from outside. `elements(selector)` gives those in the page and `wordsOf` the text of one.
 */
export function finder(elements, wordsOf) {
  /** What was kept of an element can hold a selector that is none. */
  function all(selector) {
    try {
      return elements(selector)
    } catch {
      return []
    }
  }
  const alike = (tag, text) => all(tag).filter((element) => wordsOf(element) === text)

  /** The element and what is around it, up to where another one like it begins. In a list that is its row. */
  function rowsOf(element, like) {
    const rows = [element]
    for (let up = element.parentElement; up && !like.some((other) => other !== element && up.contains(other)); up = up.parentElement) rows.push(up)
    return rows
  }

  /** The words that tell one button "Remove" from the others in a list, or '' if there is only one. */
  function row(element) {
    const like = alike(element.localName, wordsOf(element))
    return like.some((other) => other !== element) ? wordsOf(rowsOf(element, like).at(-1)) : ''
  }

  /** The element, or null: rather nothing than something else. */
  function find({ selector, tag, text, row }) {
    const [one, ...others] = all(selector)
    const only = others.length ? null : one
    const same = only && wordsOf(only) === text
    // The second row can be another row now, so a place alone says nothing.
    const isPlace = selector.includes(':nth-')
    if (only && (/#[^ >]+$/.test(selector) || (same && !isPlace))) return only
    const like = alike(tag, text)
    if (same && !like.includes(only)) like.push(only)
    if (row) {
      const found = like.filter((element) => rowsOf(element, like).some((around) => wordsOf(around) === row))
      return found.includes(only) ? only : found.length === 1 ? found[0] : null
    }
    if (like.length === 1 && (text || same)) return like[0]
    return only && !like.length && !isPlace ? only : null
  }

  const short = (element) => wordsOf(element).slice(0, 40)
  /** What the elements around it with the same tag say, for `stay`. */
  function others(element) {
    const like = all(element.localName)
    const at = like.indexOf(element)
    return like.slice(Math.max(0, at - 20), at + 21).filter((other) => other !== element).map(short)
  }

  /**
   * The same for a pin. A comment often changes the words of its element, so it stays at that place when something new
   * stands there. What says what another one said before has only moved up.
   */
  function stay(old) {
    const found = find(old)
    if (found) return found
    const [one, ...more] = all(old.selector)
    return one && !more.length && short(one) !== old.text.slice(0, 40) && !old.others.includes(short(one)) ? one : null
  }
  return { row, find, others, stay }
}
