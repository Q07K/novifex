import assert from 'node:assert/strict'
import { test } from 'node:test'
import { colourIn, partsWithColours } from '../src/chat/colours.js'

test('colours are read in every form that a model writes', () => {
  const all = {
    '#1494AB': 'rgb(20 148 171)',
    '#1494ab80': 'rgb(20 148 171 / 0.502)',
    '#fff': 'rgb(255 255 255)',
    '#0f08': 'rgb(0 255 0 / 0.533)',
    'rgb(20, 148, 171)': 'rgb(20 148 171)',
    'RGBA(20,148,171,.5)': 'rgb(20 148 171 / 0.5)',
    'rgb(20 148 171 / 50%)': 'rgb(20 148 171 / 0.5)',
    'rgb(100%, 0%, 50%)': 'rgb(255 0 127.5)',
    'hsl(189, 79%, 37%)': 'hsl(189 79% 37%)',
    'hsla(189deg 79% 37% / 0.2)': 'hsl(189 79% 37% / 0.2)',
    'hsl(0.5turn 50 50)': 'hsl(180 50% 50%)',
    'hsl(-30, 50%, 50%)': 'hsl(330 50% 50%)',
    'oklch(0.62 0.1 215)': 'oklch(0.62 0.1 215)',
    'oklch(62% 0.1 215 / 40%)': 'oklch(0.62 0.1 215 / 0.4)',
    'oklch(62% 50% none)': 'oklch(0.62 0.2 0)',
    // A browser takes these, too, and shows the nearest one that there is.
    'rgb(300, -5, 0)': 'rgb(255 0 0)',
    'hsl(10 50% 50% / 3)': 'hsl(10 50% 50%)',
  }
  for (const [text, css] of Object.entries(all)) assert.equal(colourIn(text), css, text)
})

test('nothing else becomes a style', () => {
  const none = [
    '', '#', '#12', '#12345', '#1234567', '#ggg', '#1494AB;', ' #1494AB', '1494AB', 'red', 'rgb()', 'rgb(1, 2)', 'rgb(1, 2, 3, 4, 5)', 'rgb(1 2, 3)', 'rgb(1 2 3 4)', 'rgb(1, 2, 3 / 4)',
    'rgb(a, b, c)', 'rgb(1e999, 2, 3)', 'rgb(1deg 2 3)', 'hsl(10%, 50%, 50%)', 'oklcha(0.5 0.1 200)', 'oklch(0.6, 0.1, 200)', 'rgb(var(--a), 0, 0)', 'rgb(1, 2, 3) url(https://example.com/a)', 'url(https://example.com/a)',
    'var(--color-text)', 'rgb(1, 2, 3); position: fixed', 'rgb(1, 2, 3)\n', 'color(srgb 1 0 0)', 'linear-gradient(red, blue)', 'image-set("a.png" 1x)', 'rgb(from red r g b)',
  ]
  for (const text of none) assert.equal(colourIn(text), '', text)
})

test('only whole #rrggbb stand out in a text', () => {
  const values = (text) => partsWithColours(text).filter((_, n) => n % 2)
  assert.deepEqual(partsWithColours('Use #1494AB, then #ffb000.'), ['Use ', '#1494AB', ', then ', '#ffb000', '.'])
  assert.deepEqual(values('#1494AB입니다 (#ffb000)/#000000'), ['#1494AB', '#ffb000'])
  for (const text of ['no colour', '#fff', '#1494AB80', 'a#1494AB', 'https://example.com/#1494AB', '#1494AB-dark', '##1494AB', '&#123456;', '']) assert.deepEqual(values(text), [], text)
  assert.deepEqual(values('--brand: #1494AB; --other:#FFB000'), ['#1494AB', '#FFB000'])
})
