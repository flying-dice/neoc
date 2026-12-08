--!strict
-- @neoc/yaml as a script sees it: its answers (yaml.json), then what it asserts.
local yaml = require("@neoc/yaml")
local out = {}

type Config = { name: string, port: number, tags: { string }, db: { host: string }? }

-- what encode writes: keys sorted, a table without holes a sequence, nil `null`
out.encode = {
  yaml.encode({ name = "bob", tags = { "a", "b" }, server = { host = "localhost" }, on = true, ratio = 1.5 }),
  yaml.encode(42),
  yaml.encode("hello"),
  yaml.encode(nil),
  yaml.encode({ 1, { id = 2 } }),
  yaml.encode({ text = "two\nlines", n = 0 / 0 }),
}

-- what decode_string reads
out.decode = yaml.decode_string("name: alice\nport: 8080\ntags: [a, b]\ndb:\n  host: localhost\n")
out.scalars = { yaml.decode_string("hello\n"), yaml.decode_string("42"), yaml.decode_string("true") }
out.nothing = { yaml.decode_string(""), yaml.decode_string("~"), yaml.decode_string("# only a comment\n") }
out.flattened = yaml.decode_string("1: one\ntrue: yes\nat: 2001-12-14t21:59:43.10-05:00\nhex: 0x10\nbase: &x [1]\ncopy: *x\nnan: .nan\n")
out.buffer_input = yaml.decode_string(buffer.fromstring("from: buffer\n"))

-- a description with YAML's own syntax in it survives a round trip
local description = "Key: value # not a comment\n- not a list\n'quoted' \"double\" @at !tag"
out.description = yaml.decode_string((assert(yaml.encode({ description = description }))))

-- a failure is `(nil, err)`
for name, text in
  {
    unclosed = "key: [unclosed",
    unknown_anchor = "ok: 1\nkey: *nope",
    tagged = "!Tag x",
    sequence_key = "? [1, 2]\n: v",
    two_documents = "a: 1\n---\nb: 2",
  } :: { [string]: string }
do
  local value, why = yaml.decode_string(text)
  out["fails_" .. name] = { value == nil, why ~= nil and why.kind or false }
end

-- what it asserts
do
  -- the same table comes back
  local original = { user = { name = "carol", active = true, scores = { 1, 2.5 } }, list = { { id = 1 }, { id = 2 } } }
  local text = assert(yaml.encode(original))
  local back = yaml.decode_string(text) :: typeof(original)
  assert(back.user.name == "carol" and back.user.active == true and back.user.scores[2] == 2.5 and back.list[2].id == 2)

  -- a typed document: this script's own knowledge of its file
  local config = yaml.decode_string("name: svc\nport: 80\ntags: [x]\n") :: Config
  assert(config.name == "svc" and config.port == 80 and config.tags[1] == "x" and config.db == nil)

  -- typed errors
  local _, syntax = yaml.decode_string("ok: 1\nkey: *nope")
  assert(syntax ~= nil and syntax.kind == "syntax" and syntax.op == "@neoc/yaml.decode_string")
  if syntax.kind == "syntax" then
    assert(syntax.line == 2 and syntax.column == 6 and syntax.reason == "alias references unknown anchor")
  end
  assert(tostring(syntax) == "@neoc/yaml.decode_string: syntax: line 2, column 6: alias references unknown anchor")
  local _, invalid = yaml.decode_string("a: 1\n---\nb: 2")
  assert(invalid ~= nil and invalid.kind == "invalid")

  -- limits: nesting past the parser's is an error, not a stack overflow; a cycle or a value nested too deep is `unsupported`, a function an argument error
  local deep, tooDeep = yaml.decode_string(string.rep("[", 100000) .. string.rep("]", 100000))
  assert(deep == nil and tooDeep ~= nil and tooDeep.kind == "syntax")
  local cycle: { [string]: any } = {}
  cycle.self = cycle
  local _, loop = yaml.encode(cycle)
  assert(loop ~= nil and loop.kind == "unsupported" and loop.op == "@neoc/yaml.encode")
  assert(not pcall(yaml.encode, print) and not pcall(yaml.encode, buffer.create(2)))

  -- a reader and a writer: any value with `read_all`, or `write`
  local reader = {
    read_all = function(): string
      return "name: alice\n"
    end,
  }
  local fromReader, readError = yaml.decode(reader)
  assert(readError == nil and (fromReader :: { name: string }).name == "alice")
  local written = ""
  local writer = {
    write = function(_self: any, piece: string)
      written ..= piece
    end,
  }
  local done, writeError = yaml.encode_to({ name = "bob" }, writer)
  assert(done == true and writeError == nil and written == "name: bob\n")
  assert(not pcall(yaml.decode :: any, "not a reader") and not pcall(yaml.encode_to :: any, {}, "not a writer"))
end

return out
