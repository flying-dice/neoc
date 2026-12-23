import re, struct, time
from functools import cmp_to_key

def numbers():
    inside = 0
    for py in range(160):
        ci = py / 80 - 1
        for px in range(240):
            cr, zr, zi, n = px / 80 - 2, 0.0, 0.0, 0
            while n < 60:
                r2, i2 = zr * zr, zi * zi
                if r2 + i2 > 4: break
                zi = 2 * zr * zi + ci
                zr = r2 - i2 + cr
                n += 1
            inside += n
    sieve = [True] * 300001
    count = 0
    for i in range(2, 300001):
        if sieve[i]:
            count += 1
            for j in range(i * i, 300001, i):
                sieve[j] = False
    x = 1
    for _ in range(500000):
        x = (x * 48271) % 2147483647
    return inside + count + x

def records():
    rows = []
    for i in range(1, 60001):
        rows.append({"id": i, "name": f"user{i}", "score": (i * 7919) % 1000, "active": i % 3 != 0, "group": f"g{i % 50}"})
    sums, kept = {}, []
    for row in rows:
        if row["active"] and row["score"] > 200:
            sums[row["group"]] = sums.get(row["group"], 0) + row["score"]
            kept.append({"id": row["id"], "label": row["name"], "score": row["score"] * 2})
    total = 0
    for s in sums.values(): total += s
    for row in kept: total += row["score"]
    return total

def strings():
    lines = []
    for i in range(1, 15001):
        lines.append(f"id={i},name=item {i},price={i % 97},tag=a;b;c")
    text = "\n".join(lines)
    total = 0
    for line in text.split("\n"):
        for field in line.split(","):
            at = field.find("=")
            if at >= 0:
                key, value = field[:at], field[at + 1:]
                if key == "price": total += int(value)
                elif key == "tag": total += len(value.split(";"))
                elif key == "name": total += len(value.upper())
    return total

def sorting():
    rows, x = [], 42
    for i in range(1, 50001):
        x = (x * 48271) % 2147483647
        rows.append({"key": x % 100000, "id": i})
    def order(a, b):
        if a["key"] != b["key"]: return -1 if a["key"] < b["key"] else 1
        return -1 if a["id"] < b["id"] else 1
    rows.sort(key=cmp_to_key(order))
    total = 0
    for i in range(0, len(rows), 1000): total += rows[i]["key"] * (i + 1)
    return total

def coroutines():
    def counter(start):
        n = start
        def add(by):
            nonlocal n
            n += by
            return n
        return add
    total = 0
    for i in range(1, 100001):
        add = counter(i); add(1); total += add(2)
    def gen(first):
        got = first
        for _ in range(10): got = yield got + 1
    for i in range(1, 10001):
        g = gen(i); value = next(g)
        for _ in range(9): value = g.send(value)
        total += value
    return total

ESC = {'"': '\\"', "\\": "\\\\", "\n": "\\n", "\t": "\\t"}
ESC_RE = re.compile(r'["\\\n\t]')
def encode(value, out):
    if isinstance(value, dict):
        out.append("{"); first = True
        for k, v in value.items():
            if not first: out.append(",")
            first = False
            encode(k, out); out.append(":"); encode(v, out)
        out.append("}")
    elif isinstance(value, list):
        out.append("[")
        for i, v in enumerate(value):
            if i: out.append(",")
            encode(v, out)
        out.append("]")
    elif isinstance(value, str):
        out.append('"'); out.append(ESC_RE.sub(lambda m: ESC[m[0]], value)); out.append('"')
    elif value is True: out.append("true")
    elif value is False: out.append("false")
    else: out.append("%.14g" % value)

NUM = re.compile(r"[\d.eE+-]+"); UNESC = re.compile(r"\\(.)"); BACK = {"n": "\n", "t": "\t", '"': '"', "\\": "\\"}
def decode(text):
    at = 0
    def space():
        nonlocal at
        while True:
            c = text[at] if at < len(text) else ""
            if c == " " or c == "\n" or c == "\t" or c == "\r": at += 1
            else: return c
    def string():
        nonlocal at
        start = at = at + 1
        escaped = False
        while True:
            c = text[at]
            if c == '"': break
            if c == "\\": escaped = True; at += 1
            at += 1
        raw = text[start:at]; at += 1
        return UNESC.sub(lambda m: BACK[m[1]], raw) if escaped else raw
    def value():
        nonlocal at
        c = space()
        if c == '"': return string()
        if c == "{":
            result = {}; at += 1
            if space() == "}": at += 1; return result
            while True:
                space(); key = string(); space(); at += 1
                result[key] = value()
                after = space(); at += 1
                if after == "}": return result
        if c == "[":
            result = []; at += 1
            if space() == "]": at += 1; return result
            while True:
                result.append(value())
                after = space(); at += 1
                if after == "]": return result
        if c == "t": at += 4; return True
        if c == "f": at += 5; return False
        m = NUM.match(text, at); at = m.end()
        return float(m[0])
    return value()

def json():
    items = [{"id": i, "title": f'Item "{i}"', "price": i / 4, "stock": i % 2 == 0, "tags": ["red", "green", "blue"], "size": {"w": i, "h": i * 2}} for i in range(1, 3001)]
    out = []
    encode({"items": items, "total": 3000}, out)
    text = "".join(out)
    back = decode(text)
    total = len(text) + back["total"]
    for item in back["items"]: total += item["price"] + len(item["tags"]) + item["size"]["h"] + len(item["title"])
    return total

def template():
    page = '<li id={{id}} class="{{kind}}"><b>{{name}}</b> costs {{price}} in {{place}}</li>\n'
    safe = {"&": "&amp;", "<": "&lt;", ">": "&gt;"}
    hole, bad = re.compile(r"{{(\w+)}}"), re.compile("[&<>]")
    out = []
    for i in range(1, 20001):
        row = {"id": i, "kind": "row", "name": f"Thing <{i}>", "price": i % 90, "place": "A & B"}
        out.append(hole.sub(lambda m: bad.sub(lambda c: safe[c[0]], str(row[m[1]])), page))
    return len("".join(out))

def buffers():
    size = 40000
    data = bytearray(size * 16)
    u32, f64, u16 = struct.Struct("<I"), struct.Struct("<d"), struct.Struct("<H")
    for i in range(size):
        at = i * 16
        u32.pack_into(data, at, i); f64.pack_into(data, at + 4, i * 0.5); u16.pack_into(data, at + 12, i % 65536); data[at + 14] = i % 256
    total = 0
    for i in range(size):
        at = i * 16
        total += u32.unpack_from(data, at)[0] + f64.unpack_from(data, at + 4)[0] + u16.unpack_from(data, at + 12)[0]
    a, b = 1, 0
    for byte in data:
        a = (a + byte) % 65521
        b = (b + a) % 65521
    return total + (a ^ b)

class Tree:
    __slots__ = ("left", "right")
    def __init__(self, left, right): self.left = left; self.right = right
def tree(depth):
    return Tree(None, None) if depth == 0 else Tree(tree(depth - 1), tree(depth - 1))
def walk(node):
    left, right = node.left, node.right
    return 1 + (walk(left) if left else 0) + (walk(right) if right else 0)
def churn():
    long = tree(14); total = 0
    for _ in range(100): total += walk(tree(10))
    return total + walk(long)

class Shape:
    def __init__(self, x, y): self.x = x; self.y = y
    def move(self, dx, dy): self.x += dx; self.y += dy
    def area(self): return 0
    def far(self): return self.x * self.x + self.y * self.y
class Rect(Shape):
    def __init__(self, x, y, w, h): self.x = x; self.y = y; self.w = w; self.h = h
    def area(self): return self.w * self.h
def methods():
    shapes = [Rect(i, i, 2, 3) if i % 2 == 0 else Shape(i, i) for i in range(1, 1001)]
    total = 0
    for _ in range(500):
        for shape in shapes:
            shape.move(1, -1)
            total += shape.area() + shape.far() % 7
    return total

for f in (numbers, records, strings, sorting, coroutines, json, template, buffers, churn, methods):
    times = []
    for _ in range(7):
        start = time.perf_counter(); result = f(); times.append((time.perf_counter() - start) * 1000)
    times.sort()
    print(f"{f.__name__} {times[0]:.2f} {times[3]:.2f} {result:.10g}")
