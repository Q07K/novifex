import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'

// OpenPencil draws a broken reference as an empty box without an error, so check them here.
test('the design file has unique ids, no broken references and no raw colours', async () => {
  const path = new URL('../design/novifex.pen', import.meta.url)
  const { children, variables } = JSON.parse(await readFile(path, 'utf8'))
  const nodes = new Map()
  const all = []

  const collect = (node) => {
    all.push(node)
    assert.ok(node.id && !nodes.has(node.id), `missing or repeated id: ${node.id}`)
    nodes.set(node.id, node)
    node.children?.forEach(collect)
  }
  children.forEach(collect)

  const inside = (node, id) => node.children?.some((child) => child.id === id || inside(child, id))
  for (const node of all) {
    if (node.type !== 'ref') continue
    const component = nodes.get(node.ref)
    assert.ok(component?.reusable, `${node.id}: no component ${node.ref}`)
    for (const id of Object.keys(node.descendants ?? {})) {
      assert.ok(inside(component, id), `${node.id}: ${node.ref} has no ${id}`)
    }
  }
  JSON.stringify(children, (key, value) => {
    if (['fill', 'stroke', 'color'].includes(key)) assert.match(value, /^\$color-/, 'use a colour variable')
    if (key !== 'content' && typeof value === 'string' && value.startsWith('$')) {
      assert.ok(Object.hasOwn(variables, value.slice(1)), `no variable ${value}`)
    }
    return value
  })
})
