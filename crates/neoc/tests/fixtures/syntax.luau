--!strict
-- Luau syntax and types with the module declarations: type annotations, `local x: T`, type aliases that name a
-- module's resource type (the declarations export them), `continue`, compound assignment, string interpolation,
-- if-expressions and generic functions, and Luau's `buffer` library. Type-checked in strict mode against the
-- generated declarations (crates/neoc-vm/tests/it/strict_luau.rs) and RUN by `neoc run` in crates/neoc/tests/cli.rs
-- (`run_a_typed_luau_script_with_annotations_interpolation_and_continue`), which asserts its output: edit the two
-- together.
local json = require("@neoc/json")
local semver = require("@neoc/semver")
local time = require("@neoc/time")
local url = require("@neoc/url")

-- a module's resource types are named `<ns>_<module>_<Type>`; an alias of one reads better in a script
type Timeout = neoc_time_Duration
type Parsed = neoc_url_Url

local function describe(version: neoc_semver_Version): string
  return `v{version.major}.{version.minor}.{version.patch}`
end

local function budget(limit: Timeout?): number
  local fallback: Timeout = time.Duration.from_secs(30)
  return (limit or fallback):as_secs()
end

local function host_of(target: Parsed): string
  return target.host or "localhost"
end

-- a typed local, compound assignment, `continue`, string interpolation
local total: number = 0
for index, word in { "a", "bb", "ccc" } do
  if #word < 2 then
    continue
  end
  total += #word * index
end
local label = if total > 3 then "big" else "small"
print(`total {total} is {label}`)

-- a generic function over a module value
local function first<T>(items: { T }): T?
  return items[1]
end
local found = first { json.object(), json.object() }
if found then
  found:set("x", 1)
end

-- the result pair as a typed local
local parsed: Parsed?, err = url.Url.parse("https://example.com/path")
if parsed == nil then
  error(tostring(err))
end
local release = assert(semver.Version.parse("1.2.3"))
print(host_of(parsed), describe(release), budget(nil))

-- Luau's `buffer`: luau-lsp's own types, and the engine `neoc run` scripts get
local function header(magic: string, size: number): buffer
  local b = buffer.create(4 + #magic)
  buffer.writeu32(b, 0, size)
  buffer.writestring(b, 4, magic)
  return b
end
local packet = header("neoc", 258)
print(buffer.len(packet), buffer.readu8(packet, 1), buffer.readstring(packet, 4, 4))
