// What the entries of a list of folders are called, where the person chooses one. Only rules, so that they can be tested without a screen.
import { keyOf, namesOf } from './rules.js'

/**
 * folder → the name of its project, with the path if another project in the list has the same name. A copy of a project also says
 * the name of its own folder. `projectAt` is that of projects.js.
 */
export function labelsOf(folders, projectAt) {
  const own = namesOf(folders)
  const all = folders.map((folder) => [folder, projectAt(folder)])
  const alike = (a, b) => a.key !== b.key && a.name.toLowerCase() === b.name.toLowerCase()
  return Object.fromEntries(all.map(([folder, project]) => {
    const more = all.some(([, other]) => alike(project, other)) ? folder : keyOf(folder) !== project.key ? own[folder] : ''
    return [folder, more ? `${project.name} (${more})` : project.name]
  }))
}
