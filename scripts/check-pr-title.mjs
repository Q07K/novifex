// Pull request titles become the commit subject on main, so they follow Conventional Commits.
import { pathToFileURL } from 'node:url'

export const types = ['feat', 'fix', 'docs', 'refactor', 'perf', 'test', 'build', 'ci', 'chore', 'revert']
const pattern = new RegExp(`^(${types.join('|')})(\\([a-z0-9-]+\\))?!?: \\S.*[^.\\s]$`)

export function titleProblem(title) {
  if (title.length > 72) return `Title is ${title.length} characters. Keep it to 72 or fewer.`
  if (!pattern.test(title)) {
    return `Title must look like "fix(models): keep the reply when the server closes". Types: ${types.join(', ')}. No full stop at the end.`
  }
  return null
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const problem = titleProblem(process.env.PR_TITLE ?? '')
  if (problem) {
    console.error(problem)
    process.exit(1)
  }
  console.log('Title is fine.')
}
