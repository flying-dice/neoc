function numbers() {
  let inside = 0
  for (let py = 0; py < 160; py++) {
    const ci = py / 80 - 1
    for (let px = 0; px < 240; px++) {
      const cr = px / 80 - 2
      let zr = 0, zi = 0, n = 0
      while (n < 60) {
        const r2 = zr * zr, i2 = zi * zi
        if (r2 + i2 > 4) break
        zi = 2 * zr * zi + ci; zr = r2 - i2 + cr; n++
      }
      inside += n
    }
  }
  const sieve = new Array(300001).fill(true)
  let count = 0
  for (let i = 2; i <= 300000; i++) if (sieve[i]) { count++; for (let j = i * i; j <= 300000; j += i) sieve[j] = false }
  let x = 1
  for (let i = 0; i < 500000; i++) x = (x * 48271) % 2147483647
  return inside + count + x
}
function records() {
  const rows = []
  for (let i = 1; i <= 60000; i++) rows.push({ id: i, name: `user${i}`, score: (i * 7919) % 1000, active: i % 3 !== 0, group: `g${i % 50}` })
  const sums = new Map(), kept = []
  for (const row of rows) if (row.active && row.score > 200) {
    sums.set(row.group, (sums.get(row.group) ?? 0) + row.score)
    kept.push({ id: row.id, label: row.name, score: row.score * 2 })
  }
  let total = 0
  for (const s of sums.values()) total += s
  for (const row of kept) total += row.score
  return total
}
function strings() {
  const lines = []
  for (let i = 1; i <= 15000; i++) lines.push(`id=${i},name=item ${i},price=${i % 97},tag=a;b;c`)
  const text = lines.join("\n")
  let total = 0
  for (const line of text.split("\n")) for (const field of line.split(",")) {
    const at = field.indexOf("=")
    if (at >= 0) {
      const key = field.slice(0, at), value = field.slice(at + 1)
      if (key === "price") total += Number(value)
      else if (key === "tag") total += value.split(";").length
      else if (key === "name") total += value.toUpperCase().length
    }
  }
  return total
}
function sorting() {
  const rows = []
  let x = 42
  for (let i = 1; i <= 50000; i++) { x = (x * 48271) % 2147483647; rows.push({ key: x % 100000, id: i }) }
  rows.sort((a, b) => a.key !== b.key ? a.key - b.key : a.id - b.id)
  let total = 0
  for (let i = 0; i < rows.length; i += 1000) total += rows[i].key * (i + 1)
  return total
}
function coroutines() {
  const counter = start => { let n = start; return by => (n += by) }
  let total = 0
  for (let i = 1; i <= 100000; i++) { const add = counter(i); add(1); total += add(2) }
  function* gen(first) { let got = first; for (let k = 0; k < 10; k++) got = yield got + 1 }
  for (let i = 1; i <= 10000; i++) {
    const g = gen(i); let value = g.next().value
    for (let k = 0; k < 9; k++) value = g.next(value).value
    total += value
  }
  return total
}
const ESC = { '"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t" }
function encode(value, out) {
  if (Array.isArray(value)) {
    out.push("[")
    value.forEach((v, i) => { if (i) out.push(","); encode(v, out) })
    out.push("]")
  } else if (typeof value === "object") {
    out.push("{"); let first = true
    for (const k in value) { if (!first) out.push(","); first = false; encode(k, out); out.push(":"); encode(value[k], out) }
    out.push("}")
  } else if (typeof value === "string") out.push('"', value.replace(/["\\\n\t]/g, c => ESC[c]), '"')
  else out.push(String(value))
}
const BACK = { n: "\n", t: "\t", '"': '"', "\\": "\\" }
function decode(text) {
  let at = 0
  const space = () => { for (;;) { const c = text.charCodeAt(at); if (c === 32 || c === 10 || c === 9 || c === 13) at++; else return c } }
  const str = () => {
    const from = ++at; let escaped = false
    for (;;) { const c = text.charCodeAt(at); if (c === 34) break; if (c === 92) { escaped = true; at++ } at++ }
    const raw = text.slice(from, at); at++
    return escaped ? raw.replace(/\\(.)/g, (_, c) => BACK[c]) : raw
  }
  const value = () => {
    const c = space()
    if (c === 34) return str()
    if (c === 123) {
      const result = {}; at++
      if (space() === 125) { at++; return result }
      for (;;) { space(); const key = str(); space(); at++; result[key] = value(); const after = space(); at++; if (after === 125) return result }
    }
    if (c === 91) {
      const result = []; at++
      if (space() === 93) { at++; return result }
      for (;;) { result.push(value()); const after = space(); at++; if (after === 93) return result }
    }
    if (c === 116) { at += 4; return true }
    if (c === 102) { at += 5; return false }
    const num = /[\d.eE+-]+/y; num.lastIndex = at
    const m = num.exec(text)[0]; at += m.length
    return Number(m)
  }
  return value()
}
function json() {
  const items = []
  for (let i = 1; i <= 3000; i++) items.push({ id: i, title: `Item "${i}"`, price: i / 4, stock: i % 2 === 0, tags: ["red", "green", "blue"], size: { w: i, h: i * 2 } })
  const out = []
  encode({ items, total: 3000 }, out)
  const text = out.join(""), back = decode(text)
  let total = text.length + back.total
  for (const item of back.items) total += item.price + item.tags.length + item.size.h + item.title.length
  return total
}
function template() {
  const page = '<li id={{id}} class="{{kind}}"><b>{{name}}</b> costs {{price}} in {{place}}</li>\n'
  const safe = { "&": "&amp;", "<": "&lt;", ">": "&gt;" }, out = []
  for (let i = 1; i <= 20000; i++) {
    const row = { id: i, kind: "row", name: `Thing <${i}>`, price: i % 90, place: "A & B" }
    out.push(page.replace(/{{(\w+)}}/g, (_, name) => String(row[name]).replace(/[&<>]/g, c => safe[c])))
  }
  return out.join("").length
}
function buffers() {
  const size = 40000, data = new DataView(new ArrayBuffer(size * 16)), bytes = new Uint8Array(data.buffer)
  for (let i = 0; i < size; i++) {
    const at = i * 16
    data.setUint32(at, i, true); data.setFloat64(at + 4, i * 0.5, true); data.setUint16(at + 12, i % 65536, true); data.setUint8(at + 14, i % 256)
  }
  let total = 0
  for (let i = 0; i < size; i++) { const at = i * 16; total += data.getUint32(at, true) + data.getFloat64(at + 4, true) + data.getUint16(at + 12, true) }
  let a = 1, b = 0
  for (const byte of bytes) { a = (a + byte) % 65521; b = (b + a) % 65521 }
  return total + (a ^ b)
}
const tree = depth => depth === 0 ? { left: null, right: null } : { left: tree(depth - 1), right: tree(depth - 1) }
const walk = node => 1 + (node.left ? walk(node.left) : 0) + (node.right ? walk(node.right) : 0)
function churn() {
  const long = tree(14); let total = 0
  for (let i = 0; i < 100; i++) total += walk(tree(10))
  return total + walk(long)
}
class Shape {
  constructor(x, y) { this.x = x; this.y = y }
  move(dx, dy) { this.x += dx; this.y += dy }
  area() { return 0 }
  far() { return this.x * this.x + this.y * this.y }
}
class Rect extends Shape { constructor(x, y, w, h) { super(x, y); this.w = w; this.h = h } area() { return this.w * this.h } }
function methods() {
  const shapes = []
  for (let i = 1; i <= 1000; i++) shapes.push(i % 2 === 0 ? new Rect(i, i, 2, 3) : new Shape(i, i))
  let total = 0
  for (let k = 0; k < 500; k++) for (const shape of shapes) { shape.move(1, -1); total += shape.area() + shape.far() % 7 }
  return total
}
for (const f of [numbers, records, strings, sorting, coroutines, json, template, buffers, churn, methods]) {
  const times = []
  let result
  for (let i = 0; i < 7; i++) { const start = performance.now(); result = f(); times.push(performance.now() - start) }
  times.sort((a, b) => a - b)
  console.log(f.name, times[0].toFixed(2), times[3].toFixed(2), +result.toPrecision(10))
}
