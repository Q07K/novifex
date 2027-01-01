// The hooks of a plugin: { on, matcher, command, wakes, unused }, see wire/src/extend.rs. `unused` says why one never runs.

/** The hooks that run once the person has allowed them. */
export const runs = ({ hooks = [] }) => hooks.filter(({ unused }) => !unused)

/** Whether turning a plugin on does anything. */
export const usable = (plugin, servers, skills) => Boolean(servers.length || skills.length || runs(plugin).length)

/** Those that run by the time at which they do, and the others by the reason: lists of [name, hooks]. */
export function grouped(hooks) {
  const by = (all, key) => [...Map.groupBy(all, (hook) => hook[key])]
  return { used: by(runs({ hooks }), 'on'), unused: by(hooks.filter(({ unused }) => unused), 'unused') }
}
