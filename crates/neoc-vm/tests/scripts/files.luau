--!strict
-- Files as @neoc/io readers and writers: what a script is answered (files.json). `Writer:write` / `flush`, `Reader` over
-- a file, and `io.copy`. It works in a directory of its own under the system's temporary directory and removes it at the end.
local fs = require("@neoc/fs")
local io = require("@neoc/io")
local path = require("@neoc/path")
local env = require("@neoc/env")
local random = require("@neoc/random")

local function reader(file: string): neoc_io_Reader
  return (assert(fs.open(file)))
end
local function writer(file: string): neoc_io_Writer
  return (assert(fs.create(file)))
end
local function appender(file: string): neoc_io_Writer
  return (assert(fs.append(file)))
end

local dir = path.join(env.temp_dir(), "neoc-scripts-files-" .. random.uuid_v4())
local function p(name: string): string
  return path.join(dir, name)
end

-- a call's answer as plain values: the value (`false` for nil) and whether there was no error
local function answer(value: unknown, err: unknown): { unknown }
  return { if value == nil then false else value, err == nil }
end

local function body(): { [string]: any }
  local out: { [string]: any } = {}
  assert(fs.create_dir(dir))

  -- write and flush
  local w = writer(p("w"))
  out.created_empty = answer(fs.read(p("w")))
  out.write =
    { answer(w:write("hello ")), answer(w:write("")), answer(w:write("world\n")), answer(w:flush()), answer(w:flush()) }
  out.written = answer(fs.read(p("w")))
  local binary = writer(p("bin"))
  binary:write("\0\1\2\254\255")
  binary:flush()
  out.binary = fs.read(p("bin")) == "\0\1\2\254\255"
  local big = writer(p("big"))
  for _ = 1, 100 do
    big:write(string.rep("x", 1000))
  end
  big:flush()
  out.big = #assert(fs.read(p("big")))

  -- truncate and append
  local again = writer(p("w"))
  again:write("x")
  again:flush()
  local more = appender(p("w"))
  more:write("yz")
  more:flush()
  local fresh = appender(p("fresh"))
  fresh:write("new")
  fresh:flush()
  out.truncate_and_append = { answer(fs.read(p("w"))), answer(fs.read(p("fresh"))) }

  -- a file read through a Reader
  fs.write(p("lines"), "one\r\ntwo\n\nlast")
  local lines = reader(p("lines"))
  out.read_line = {
    answer(lines:read_line()),
    answer(lines:read_line()),
    answer(lines:read_line()),
    answer(lines:read_line()),
    answer(lines:read_line()),
  }
  local chunks = reader(p("lines"))
  out.read = {
    answer(chunks:read(3)),
    answer(chunks:read(2)),
    answer(chunks:read_all()),
    answer(chunks:read(1)),
    answer(chunks:read_all()),
  }
  out.read_big = #assert(reader(p("big")):read_all())

  -- io.copy: a string to a file, a file to a file, what is left of a reader
  local to = writer(p("copy1"))
  out.copy_string = answer(io.copy(io.from_string("from a string"), to))
  to:flush()
  local to2 = writer(p("copy2"))
  out.copy_file = answer(io.copy(reader(p("big")), to2))
  to2:flush()
  local partly = reader(p("lines"))
  partly:read_line()
  local to3 = writer(p("copy3"))
  out.copy_rest = { answer(io.copy(partly, to3)), answer(io.copy(partly, to3)) }
  to3:flush()
  out.copied = { answer(fs.read(p("copy1"))), #assert(fs.read(p("copy2"))), answer(fs.read(p("copy3"))) } :: { any }

  -- several writes without a flush reach the file once the writers are flushed, in order
  local first, second = writer(p("order")), appender(p("order2"))
  first:write("1")
  second:write("a")
  first:write("2")
  second:write("b")
  first:flush()
  second:flush()
  out.order = { answer(fs.read(p("order"))), answer(fs.read(p("order2"))) }
  return out
end

local ok, out = pcall(body)
fs.remove_dir_all(dir, { missing_ok = true })
assert(ok, out)

return out
