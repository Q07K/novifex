// Lucide shapes with rounder corners: every corner keeps its place and gets a larger radius.
// icon-join.mjs then puts the ends of strokes back on what they touched.

const sub = (a, b) => [a[0] - b[0], a[1] - b[1]]
const add = (a, b) => [a[0] + b[0], a[1] + b[1]]
const mul = (a, k) => [a[0] * k, a[1] * k]
const len = (a) => Math.hypot(a[0], a[1])
const unit = (a) => mul(a, 1 / (len(a) || 1))
const dot = (a, b) => a[0] * b[0] + a[1] * b[1]
const cross = (a, b) => a[0] * b[1] - a[1] * b[0]
const n = (x) => +x.toFixed(3)
const p = (a) => `${n(a[0])} ${n(a[1])}`

export function parse(d) {
  let i = 0
  const skip = () => { while (/[\s,]/.test(d[i] ?? '')) i++ }
  const num = () => { skip(); const m = /^[-+]?(\d*\.\d+|\d+\.?)([eE][-+]?\d+)?/.exec(d.slice(i)); if (!m) throw new Error(`number at ${i} of ${d}`); i += m[0].length; return +m[0] }
  const flag = () => { skip(); return +d[i++] }
  const subs = []
  let now = [0, 0], start = [0, 0], cmd = '', cur = null, ctrl = null
  const push = (seg) => { (cur ??= (subs.push({ segs: [], closed: false }), subs.at(-1))).segs.push(seg); now = seg.b }
  for (skip(); i < d.length; skip()) {
    if (/[a-zA-Z]/.test(d[i])) cmd = d[i++]
    const rel = cmd === cmd.toLowerCase()
    const pt = () => { const x = num(), y = num(); return rel ? [now[0] + x, now[1] + y] : [x, y] }
    const c = cmd.toUpperCase()
    let keep = null
    if (c === 'M') { now = pt(); start = now; cur = null; cmd = rel ? 'l' : 'L' }
    else if (c === 'L') push({ t: 'L', a: now, b: pt() })
    else if (c === 'H') { const x = num(); push({ t: 'L', a: now, b: [rel ? now[0] + x : x, now[1]] }) }
    else if (c === 'V') { const y = num(); push({ t: 'L', a: now, b: [now[0], rel ? now[1] + y : y] }) }
    else if (c === 'Z') { if (len(sub(now, start)) > 0.01) push({ t: 'L', a: now, b: start }); if (cur) cur.closed = true; now = start; cur = null }
    else if (c === 'A') { const rx = num(), ry = num(), rot = num(), large = flag(), sweep = flag(); push({ t: 'A', a: now, rx, ry, rot, large, sweep, b: pt() }) }
    else if (c === 'C') { const c1 = pt(), c2 = pt(); keep = c2; push({ t: 'C', a: now, c1, c2, b: pt() }) }
    else if (c === 'S') { const c1 = ctrl ? sub(mul(now, 2), ctrl) : now; const c2 = pt(); keep = c2; push({ t: 'C', a: now, c1, c2, b: pt() }) }
    else if (c === 'Q') { const q = pt(); push({ t: 'Q', a: now, q, b: pt() }) }
    else if (c === 'T') push({ t: 'L', a: now, b: pt() })
    else throw new Error(`command ${cmd}`)
    ctrl = keep
  }
  // A subpath that ends where it began is closed, with or without a z.
  for (const s of subs) if (len(sub(s.segs.at(-1).b, s.segs[0].a)) < 0.01 && s.segs.length > 2) s.closed = true
  return subs
}

// Where the tangent of a circular arc points at its two ends.
function tangents(s) {
  let r = s.rx
  const half = mul(sub(s.a, s.b), 0.5)
  const d2 = dot(half, half)
  r = Math.max(r, Math.sqrt(d2))
  const k = (s.large === s.sweep ? -1 : 1) * Math.sqrt(Math.max(0, r * r - d2) / d2)
  const c = add(mul(add(s.a, s.b), 0.5), [k * half[1], -k * half[0]])
  const at = (q) => { const v = sub(q, c); return unit(s.sweep ? [-v[1], v[0]] : [v[1], -v[0]]) }
  return [at(s.a), at(s.b)]
}

const meet = (a, d1, b, d2) => add(a, mul(d1, cross(sub(b, a), d2) / cross(d1, d2)))

function roundSub({ segs, closed }, level) {
  const list = segs.filter((s) => !(s.t === 'L' && len(sub(s.b, s.a)) < 1e-6)).map((s) => ({ ...s }))
  if (!closed) {
    const bend = (arc, line) => arc?.t === 'A' && !arc.large && arc.rx === arc.ry && arc.rx <= 2.5 && line?.t === 'L' && len(sub(line.b, line.a)) >= 2
    if (bend(list[0], list[1])) { const a = list[0].a; list.unshift({ t: 'L', a: sub(a, mul(tangents(list[0])[0], 10)), b: a, virtual: true }) }
    if (bend(list.at(-1), list.at(-2))) { const a = list.at(-1).b; list.push({ t: 'L', a, b: add(a, mul(tangents(list.at(-1))[1], 10)), virtual: true }) }
  }
  const size = list.length
  const get = (i) => (closed ? list[(i + size) % size] : list[i])
  // 1. A small arc that joins two lines smoothly is a rounded corner: put the corner back and remember its radius.
  const corners = new Map()
  const gone = new Set()
  for (let i = 0; i < size; i++) {
    const s = list[i], before = get(i - 1), after = get(i + 1)
    if (s.t !== 'A' || s.large || s.rx !== s.ry || s.rx > 2.5 || before?.t !== 'L' || after?.t !== 'L') continue
    const d1 = unit(sub(before.b, before.a)), d2 = unit(sub(after.b, after.a))
    const [t1, t2] = tangents(s)
    if (dot(t1, d1) < 0.97 || dot(t2, d2) < 0.97 || Math.abs(cross(d1, d2)) < 0.15) continue
    const v = meet(before.a, d1, after.a, d2)
    before.b = v
    after.a = v
    corners.set(before, { r: s.rx })
    gone.add(s)
  }
  // A stand-in whose arc was not taken for a corner goes away again.
  const flat = list.filter((s, i) => !gone.has(s) && !(s.virtual && !gone.has(list[i === 0 ? 1 : i - 1])))
  const m = flat.length
  // 2. The radius of each joint of two lines, and how much of each line it takes.
  const joint = flat.map((s, i) => {
    const t = closed ? flat[(i + 1) % m] : flat[i + 1]
    if (!t || s.t !== 'L' || t.t !== 'L' || len(sub(s.b, t.a)) > 0.01) return null
    const d1 = unit(sub(s.b, s.a)), d2 = unit(sub(t.b, t.a))
    const turn = Math.atan2(Math.abs(cross(d1, d2)), dot(d1, d2))
    if (turn < 0.2 || turn > 2.9) return null
    const old = corners.get(s)?.r ?? 0
    const r = old ? old * level : level * 1.1 - 0.5
    return { d1, d2, r, tan: Math.tan(turn / 2), t: r * Math.tan(turn / 2), sweep: cross(d1, d2) > 0 ? 1 : 0, v: s.b }
  })
  for (let pass = 0; pass < 3; pass++) flat.forEach((s, i) => {
    if (s.t !== 'L') return
    const before = closed ? joint[(i - 1 + m) % m] : joint[i - 1]
    const after = joint[i]
    const room = len(sub(s.b, s.a)) * (before && after ? 1 : 0.8)
    const want = (before?.t ?? 0) + (after?.t ?? 0)
    if (want > room) { if (before) before.t *= room / want; if (after) after.t *= room / want }
  })
  // 3. Write it again.
  let out = ''
  flat.forEach((s, i) => {
    const before = closed ? joint[(i - 1 + m) % m] : joint[i - 1]
    const after = joint[i]
    const a = before ? add(s.a, mul(before.d2, before.t)) : s.a
    const b = after ? sub(s.b, mul(after.d1, after.t)) : s.b
    if (i === 0) out += `M${p(s.virtual ? b : a)}`
    if (s.t === 'L') { if (!s.virtual) out += `L${p(b)}` }
    else if (s.t === 'A') out += `A${n(s.rx)} ${n(s.ry)} ${n(s.rot)} ${s.large} ${s.sweep} ${p(s.b)}`
    else if (s.t === 'C') out += `C${p(s.c1)} ${p(s.c2)} ${p(s.b)}`
    else out += `Q${p(s.q)} ${p(s.b)}`
    if (after) {
      const r = after.t / after.tan
      const to = add(after.v, mul(after.d2, after.t))
      if (after.t > 0.01) out += `A${n(r)} ${n(r)} 0 0 ${after.sweep} ${p(to)}`
    }
  })
  return closed ? `${out}Z` : out
}

const roundPath = (d, level) => parse(d).map((s) => roundSub(s, level)).join('')

/** A Lucide drawing, `[tag, attributes]` for each element, with every corner `level` times as round. */
export function corners(node, level) {
  return node.map(([tag, attrs]) => {
    if (tag === 'path') return [tag, { ...attrs, d: roundPath(attrs.d, level) }]
    if (tag === 'rect') {
      const w = +attrs.width, h = +attrs.height, rx = +(attrs.rx ?? 0)
      const r = Math.min(Math.max(rx, 1) * level, Math.min(w, h) * 0.45)
      return [tag, { ...attrs, rx: n(r), ...(attrs.ry === undefined ? {} : { ry: n(r) }) }]
    }
    if (tag === 'polygon' || tag === 'polyline') {
      const { points, ...rest } = attrs
      return ['path', { ...rest, d: roundPath(`M${points}${tag === 'polygon' ? 'z' : ''}`, level) }]
    }
    return [tag, attrs]
  })
}
