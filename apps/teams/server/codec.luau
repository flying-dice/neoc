--!strict
-- JSON text to a plain Luau value and back: a message keeps the member ids it mentions as a JSON list.
local json = require("vnd:serde_json")

local codec = {}

-- A value as JSON text. A value that cannot be JSON (a function in it) is `null`.
function codec.encode(value: any): string
  if value == nil then
    return "null"
  end
  return json.to_string(value) or "null"
end

-- JSON text as a plain value: an object or array is a table, `null` is nil. Text that is not JSON is nil.
function codec.decode(text: string): any
  local value = json.from_str(text)
  if type(value) == "userdata" then
    -- an object or an array is a handle with `to_table`; the `null` sentinel is a handle without it
    local ok, plain = pcall(function(): any
      return (value :: any):to_table()
    end)
    return if ok then plain else nil
  end
  return value
end

-- A list of strings as JSON text: an empty list is `[]`, never `{}`.
function codec.list(items: { string }): string
  if #items == 0 then
    return "[]"
  end
  return codec.encode(items)
end

-- JSON text of a list of strings as that list; anything else is an empty list.
function codec.strings(text: string?): { string }
  local value = if text then codec.decode(text) else nil
  local items: { string } = {}
  if type(value) == "table" then
    for _, item in value :: { any } do
      if type(item) == "string" then
        table.insert(items, item)
      end
    end
  end
  return items
end

return codec
