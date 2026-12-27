// What a message can start with after "/": a command of the app, a skill, or a command of the program that works on the
// chat. Where several have one name, each is also called by where it comes from: "/novifex:review", "/my:review".
import { skillIn } from './said.js'

/** The commands of the app. Their names never mean a skill, so nothing that comes with a folder can take them over. */
export const COMMANDS = ['review', 'explore']

/** Before a name, by the `from` of a skill. The engine knows the same words, see engine/src/extend/skill.rs. */
const PLACES = { app: 'novifex', person: 'my', project: 'project' }

/** A skill of a plugin already has the name of the plugin before its own. */
const wholeName = ({ name, from }) => (PLACES[from] ? `${PLACES[from]}:${name}` : name)
const last = (name) => name.split(':').at(-1).toLowerCase()

/** {role, task} if a message starts with a command of the app. */
export function commandIn(text) {
  const name = skillIn(text)
  const role = name.toLowerCase().replace(/^novifex:/, '')
  return COMMANDS.includes(role) ? { role, task: text.slice(text.indexOf(name) + name.length).trim() } : null
}

/** The command that a message starts with as earlier versions wrote it, "@review". It would go to the model as text. */
export const oldCommandIn = (text) => /^\s*@(review|explore)(?=\s|$)/.exec(text)?.[1] ?? ''

/** The skill that a message starts with, as the engine finds it: one that is on before one that is off. */
export function skillFor(text, skills) {
  const name = commandIn(text) ? '' : skillIn(text).toLowerCase()
  const one = (way) => {
    const all = skills?.filter((skill) => way(skill).toLowerCase() === name) ?? []
    return all.find((skill) => skill.on) ?? all[0]
  }
  return name ? (one(wholeName) ?? one((skill) => skill.name)) : undefined
}

/**
 * Everything to choose from, as {name, whole, about, path}, where `name` is what comes after "/", and `whole` is the same
 * with the place, which can always be typed. `skills` are those that are on,
 * in the order of the engine. `others` are commands {name, about} for the program that works on the chat. Those with
 * one name stand together, the command of the app first, and say where they come from.
 */
export function choicesOf({ commands = [], skills = [], others = [] }) {
  const seen = new Set()
  const all = [...commands.map((one) => ({ ...one, from: 'app' })), ...skills, ...others].filter((one) => {
    // Of two that nothing tells apart, the engine takes the first.
    const name = wholeName(one).toLowerCase()
    return !seen.has(name) && seen.add(name)
  })
  return [...Map.groupBy(all, ({ name }) => last(name))].flatMap(([name, same]) => {
    const isAlone = same.length === 1 && (commands.length > 0 || !COMMANDS.includes(name))
    return same.map((one) => ({ name: isAlone ? one.name : wholeName(one), whole: wholeName(one), about: one.about, path: one.path }))
  })
}

/** Those of `all` that fit what was typed after "/", the best first. `word` is in small letters. */
export function found(all, word) {
  const ways = [
    ({ name }) => [name, last(name)].some((part) => part.toLowerCase().startsWith(word)),
    // The place can always be typed, but it is not what the person sees in the row.
    ({ whole }) => whole.toLowerCase().startsWith(word),
    ({ name }) => name.toLowerCase().includes(word),
    // Whoever does not know the names finds them by what they are for.
    ({ about }) => about.toLowerCase().includes(word),
  ]
  return ways.flatMap((way, n) => all.filter((one) => way(one) && !ways.slice(0, n).some((better) => better(one))))
}

/** What to type for the first skill that has the name of a command of the app, if there is one. */
export const skillLike = (role, skills) => choicesOf({ skills }).find(({ name }) => last(name) === role)?.name
