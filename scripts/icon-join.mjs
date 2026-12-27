// Strokes that ended on another stroke must still end on it after the corners moved.
import { parse } from './icon-round.mjs'

const sub = (a, b) => [a[0] - b[0], a[1] - b[1]]
const add = (a, b) => [a[0] + b[0], a[1] + b[1]]
const mul = (a, k) => [a[0] * k, a[1] * k]
const len = (a) => Math.hypot(a[0], a[1])
const unit = (a) => mul(a, 1 / (len(a) || 1))
const n = (x) => +x.toFixed(3)

// The centre and angles of an SVG arc.
function arc(s) {
  const phi = (s.rot * Math.PI) / 180
  const cos = Math.cos(phi), sin = Math.sin(phi)
  const half = mul(sub(s.a, s.b), 0.5)
  const x = cos * half[0] + sin * half[1], y = -sin * half[0] + cos * half[1]
  let rx = Math.abs(s.rx), ry = Math.abs(s.ry)
  const grow = (x * x) / (rx * rx) + (y * y) / (ry * ry)
  if (grow > 1) { rx *= Math.sqrt(grow); ry *= Math.sqrt(grow) }
  const k = (s.large === s.sweep ? -1 : 1) * Math.sqrt(Math.max(0, (rx * rx * ry * ry - rx * rx * y * y - ry * ry * x * x) / (rx * rx * y * y + ry * ry * x * x)))
  const cx = (k * rx * y) / ry, cy = (-k * ry * x) / rx
  const mid = mul(add(s.a, s.b), 0.5)
  const c = [cos * cx - sin * cy + mid[0], sin * cx + cos * cy + mid[1]]
  const from = Math.atan2((y - cy) / ry, (x - cx) / rx)
  let turn = Math.atan2((-y - cy) / ry, (-x - cx) / rx) - from
  if (s.sweep && turn < 0) turn += 2 * Math.PI
  if (!s.sweep && turn > 0) turn -= 2 * Math.PI
  return (t) => { const a = from + turn * t; return [c[0] + rx * Math.cos(a) * cos - ry * Math.sin(a) * sin, c[1] + rx * Math.cos(a) * sin + ry * Math.sin(a) * cos] }
}

function at(s) {
  if (s.t === 'L') return (t) => add(s.a, mul(sub(s.b, s.a), t))
  if (s.t === 'A') return arc(s)
  if (s.t === 'C') return (t) => { const u = 1 - t; return [0, 1].map((i) => u * u * u * s.a[i] + 3 * u * u * t * s.c1[i] + 3 * u * t * t * s.c2[i] + t * t * t * s.b[i]) }
  return (t) => { const u = 1 - t; return [0, 1].map((i) => u * u * s.a[i] + 2 * u * t * s.q[i] + t * t * s.b[i]) }
}

const rectPath = ({ x = 0, y = 0, width, height, rx = 0, ry }) => {
  const X = +x, Y = +y, w = +width, h = +height, r = Math.min(+rx, w / 2), q = Math.min(+(ry ?? rx), h / 2)
  return r ? `M${X + r} ${Y}H${X + w - r}A${r} ${q} 0 0 1 ${X + w} ${Y + q}V${Y + h - q}A${r} ${q} 0 0 1 ${X + w - r} ${Y + h}H${X + r}A${r} ${q} 0 0 1 ${X} ${Y + h - q}V${Y + q}A${r} ${q} 0 0 1 ${X + r} ${Y}Z` : `M${X} ${Y}h${w}v${h}h${-w}Z`
}

// Every element as lists of segments.
const shape = ([tag, a]) => {
  if (tag === 'path') return parse(a.d)
  if (tag === 'line') return parse(`M${a.x1} ${a.y1}L${a.x2} ${a.y2}`)
  if (tag === 'rect') return parse(rectPath(a))
  if (tag === 'circle' || tag === 'ellipse') {
    const cx = +a.cx, cy = +a.cy, rx = +(a.r ?? a.rx), ry = +(a.r ?? a.ry)
    return parse(`M${cx - rx} ${cy}A${rx} ${ry} 0 0 1 ${cx + rx} ${cy}A${rx} ${ry} 0 0 1 ${cx - rx} ${cy}Z`)
  }
  if (tag === 'polyline' || tag === 'polygon') {
    const p = String(a.points).trim().split(/[\s,]+/)
    return parse(`M${p[0]} ${p[1]}L${p.slice(2).join(' ')}${tag === 'polygon' ? 'Z' : ''}`)
  }
  throw new Error(`unknown element ${tag}`)
}

const points = (segs) => segs.flatMap((s) => { const f = at(s), k = s.t === 'L' ? 1 : 96; return Array.from({ length: k }, (_, i) => [f(i / k), f((i + 1) / k)]) })
function toPiece(q, [a, b]) {
  const d = sub(b, a), l = d[0] * d[0] + d[1] * d[1]
  const t = l ? Math.max(0, Math.min(1, ((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l)) : 0
  return len(sub(q, add(a, mul(d, t))))
}
const near = (q, pieces) => pieces.reduce((m, p) => Math.min(m, toPiece(q, p)), Infinity)

const write = ({ segs, closed }) => {
  const p = (a) => `${n(a[0])} ${n(a[1])}`
  return `M${p(segs[0].a)}` + segs.map((s) => (s.t === 'L' ? `L${p(s.b)}` : s.t === 'A' ? `A${n(s.rx)} ${n(s.ry)} ${n(s.rot)} ${s.large} ${s.sweep} ${p(s.b)}` : s.t === 'C' ? `C${p(s.c1)} ${p(s.c2)} ${p(s.b)}` : `Q${p(s.q)} ${p(s.b)}`)).join('') + (closed ? 'Z' : '')
}

/** The open ends of a drawing: which element, which subpath, which end. */
const ends = (shapes) => shapes.flatMap((subs, e) => subs.flatMap((s, i) => (s.closed ? [] : [{ e, i, head: true }, { e, i, head: false }])))
const others = (shapes, end) => shapes.flatMap((subs, e) => subs.flatMap((s, i) => (e === end.e && i === end.i ? [] : points(s.segs))))

/** `before` is the drawing as it was, `after` with rounder corners. Returns `after` with its ends pulled back onto what they touched. */
export function join(before, after) {
  const was = before.map(shape), now = after.map(shape)
  const moved = new Set(), missed = []
  for (const end of ends(was)) {
    const old = was[end.e][end.i].segs
    const from = end.head ? old[0].a : old.at(-1).b
    const had = near(from, others(was, end))
    if (had > 0.6) continue
    const segs = now[end.e]?.[end.i]?.segs
    if (!segs) continue
    const s = end.head ? segs[0] : segs.at(-1)
    const here = end.head ? s.a : s.b
    const target = others(now, end)
    if (near(here, target) <= had + 0.02) continue
    const f = at(s)
    const length = points([s]).reduce((m, [p, q]) => m + len(sub(q, p)), 0) || 1
    const slid = (d) => f(end.head ? d / length : 1 - d / length) // d units in from the end
    let best = 0, gap = near(here, target)
    for (let d = -1; d <= Math.min(4, length * 0.8) && gap > had + 0.005; d += 0.01) { const g = near(slid(d), target); if (g < gap - 0.002) { gap = g; best = d } }
    if (had < 0.05) best += 0.04 // a hair inside, so the cap never shows past the curve
    if (gap > 0.45) { missed.push(+gap.toFixed(2)); continue }
    const point = slid(best)
    const delta = sub(point, here)
    if (end.head) { s.a = point; if (s.c1) s.c1 = add(s.c1, delta) } else { s.b = point; if (s.c2) s.c2 = add(s.c2, delta) }
    moved.add(end.e)
  }
  const out = after.map(([tag, a], e) => {
    if (!moved.has(e)) return [tag, a]
    if (tag === 'line') { const s = now[e][0].segs[0]; return [tag, { ...a, x1: n(s.a[0]), y1: n(s.a[1]), x2: n(s.b[0]), y2: n(s.b[1]) }] }
    return ['path', { ...a, d: now[e].map(write).join('') }]
  })
  return Object.assign(out, { moved: moved.size, missed })
}

/** Open ends that touch another stroke and show past it. */
export function loose(node) {
  const shapes = node.map(shape)
  return ends(shapes).flatMap((end) => {
    const segs = shapes[end.e][end.i].segs
    const s = end.head ? segs[0] : segs.at(-1)
    const here = end.head ? s.a : s.b
    const rest = others(shapes, end)
    if (near(here, rest) > 1.2) return []
    const out = unit(sub(here, at(s)(end.head ? 0.02 : 0.98)))
    const show = near(add(here, out), rest) - 1
    return show > 0.03 ? [{ at: here.map(n), show: +show.toFixed(2) }] : []
  })
}

/** Joints of `before` where `after` leaves a wider gap than the drawing had. */
export function short(before, after) {
  const was = before.map(shape), now = after.map(shape)
  return ends(was).flatMap((end) => {
    const old = was[end.e][end.i].segs
    const had = near(end.head ? old[0].a : old.at(-1).b, others(was, end))
    const segs = now[end.e]?.[end.i]?.segs
    if (had > 0.6 || !segs) return []
    const gap = near(end.head ? segs[0].a : segs.at(-1).b, others(now, end)) - had
    return gap > 0.06 ? [{ at: (end.head ? segs[0].a : segs.at(-1).b).map(n), gap: +gap.toFixed(2) }] : []
  })
}
