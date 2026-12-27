import assert from 'node:assert/strict'
import { test } from 'node:test'
import { choicesOf, COMMANDS, commandIn, found, oldCommandIn, skillFor, skillLike } from '../src/chat/commands.js'

const commands = COMMANDS.map((name) => ({ name, about: name }))
const skill = (name, from, on = true) => ({ name, from, on, about: '', path: `${from}/${name}` })
const names = (from) => choicesOf(from).map(({ name }) => name)

test('a command of the app is found with and without its place', () => {
  assert.deepEqual(commandIn('/review the login page\nand more'), { role: 'review', task: 'the login page\nand more' })
  assert.deepEqual(commandIn('  /Novifex:Explore'), { role: 'explore', task: '' })
  assert.deepEqual(commandIn('/review review'), { role: 'review', task: 'review' })
  for (const text of ['/my:review x', '/claude:review', '/reviewer', '/review/x', 'see /review', '@review x', '/novifex:make-page', '']) assert.equal(commandIn(text), null, text)
})

test('the way of earlier versions is noticed', () => {
  assert.deepEqual(['@review x', ' @explore', '@reviewer', '@review/x', 'ask @review', '/review'].map(oldCommandIn), ['review', 'explore', '', '', '', ''])
})

test('names stay short until two are the same', () => {
  const deploy = skill('deploy', 'person')
  assert.deepEqual(names({ commands, skills: [deploy] }), ['review', 'explore', 'deploy'])
  const skills = [skill('Review', 'project'), deploy, skill('review', 'person'), skill('tools:review', 'tools'), skill('make-page', 'app')]
  const others = [{ name: 'claude:review', about: '' }]
  assert.deepEqual(names({ commands, skills, others }), ['novifex:review', 'project:Review', 'my:review', 'tools:review', 'claude:review', 'explore', 'deploy', 'make-page'])
  assert.deepEqual(choicesOf({ commands, skills: [deploy] }).map(({ whole }) => whole), ['novifex:review', 'novifex:explore', 'my:deploy'])
  // The order of the engine says which of two skills the short name means.
  assert.deepEqual(names({ commands, skills: [deploy, skill('deploy', 'project')] }).slice(2), ['my:deploy', 'project:deploy'])
  assert.deepEqual(names({ skills: [skill('make-page', 'person'), skill('make-page', 'app')] }), ['my:make-page', 'novifex:make-page'])
})

test('what is typed finds the name in the row before the place', () => {
  const all = choicesOf({ commands, skills: [skill('deploy', 'person'), skill('make-page', 'app'), { ...skill('tidy', 'project'), about: 'Cleans the map' }] })
  const typed = (word) => found(all, word).map(({ name }) => name)
  assert.deepEqual(typed('m'), ['make-page', 'deploy', 'tidy'])
  assert.deepEqual(typed('my:d'), ['deploy'])
  assert.deepEqual(typed('nov'), ['review', 'explore', 'make-page'])
  assert.deepEqual(typed('page'), ['make-page'])
  assert.deepEqual(typed(''), all.map(({ name }) => name))
  assert.deepEqual(typed('zzz'), [])
})

test('no skill gets the short name of a command, also where commands do not work', () => {
  assert.deepEqual(names({ skills: [skill('review', 'project'), skill('deploy', 'project')] }), ['project:review', 'deploy'])
  // A plugin that calls itself like the app cannot stand in for it.
  const strange = [skill('deploy', 'person'), skill('my:deploy', 'my'), skill('novifex:review', 'novifex')]
  const all = choicesOf({ commands, skills: strange })
  assert.deepEqual(all.map(({ name, path }) => [name, path]), [['review', undefined], ['explore', undefined], ['deploy', 'person/deploy']])
  assert.equal(skillFor('/novifex:review', strange), undefined)
  assert.equal(skillFor('/my:deploy', strange).from, 'person')
})

test('a skill is found as the engine finds it', () => {
  const skills = [skill('deploy', 'project', false), skill('deploy', 'person'), skill('tools:check', 'tools'), skill('review', 'person')]
  const from = (text) => skillFor(text, skills)?.from
  assert.deepEqual(['/deploy now', '/project:deploy', '/My:Deploy x', '/tools:check', '/check', '/my:review', '/review', '/novifex:deploy', 'deploy'].map(from), ['person', 'project', 'person', 'tools', undefined, 'person', undefined, undefined, undefined])
  assert.equal(skillFor('/deploy', null), undefined)
  assert.equal(skillLike('review', skills), 'my:review')
  assert.equal(skillLike('explore', skills), undefined)
})
