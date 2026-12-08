"""POC helper: read the plain Luau data files Loom writes and reads (`return { ... }` of tables, strings,
numbers, booleans). Not a Luau parser; just enough for loom.config.luau and loom.lock.luau."""
import re

TOKEN = re.compile(r'''\s+|--[^\n]*|(?P<str>"(?:[^"\\]|\\.)*")|(?P<num>-?\d+(?:\.\d+)?)|(?P<id>[A-Za-z_]\w*)|(?P<p>[{}\[\]=,;])''')


def _tokens(text):
    pos = 0
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise ValueError(f"unexpected {text[pos:pos + 20]!r}")
        pos = m.end()
        if m.lastgroup:
            yield m.lastgroup, m.group(m.lastgroup)


def load(text):
    toks = list(_tokens(text))
    i = 0

    def value():
        nonlocal i
        kind, v = toks[i]
        i += 1
        if kind == "str":
            return bytes(v[1:-1], "utf-8").decode("unicode_escape")
        if kind == "num":
            return float(v) if "." in v else int(v)
        if kind == "id":
            return {"true": True, "false": False, "nil": None}[v]
        if v == "{":
            return table()
        raise ValueError(f"unexpected {v}")

    def table():
        nonlocal i
        out, arr = {}, []
        while toks[i][1] != "}":
            if toks[i][1] == "[":
                i += 1
                key = value()
                i += 2  # ] =
                out[key] = value()
            elif toks[i][0] == "id" and toks[i + 1][1] == "=":
                key = toks[i][1]
                i += 2
                out[key] = value()
            else:
                arr.append(value())
            if toks[i][1] in ",;":
                i += 1
        i += 1
        return arr if arr and not out else out

    assert toks[0] == ("id", "return")
    i = 1
    return value()


def load_file(path):
    with open(path) as f:
        return load(f.read())
