--!strict
-- Mentions in a message's text. A message keeps each mention as a reference, `<@memberId>`, never the name, which is
-- looked up when the message is shown; and the member ids it mentions as a list. `@Name` written with the whole name of
-- someone who can be mentioned is a mention too, made a reference when the message is posted. When the text goes to an
-- agent (the channel it reads, or a notification's body), each reference is written `@Name` again.
local mentions = {}

-- Someone who can be mentioned in a channel: their member id and their name.
export type Candidate = { id: string, name: string }

local TOKEN = "<@([^<>%s]+)>"

-- Whether `char`, one byte of the text, goes on with a word: a letter, a digit, `_`, or a byte of a character that is
-- not ASCII (a letter of another script, say). A name is a mention only where a word starts and ends.
local function wordy(char: string): boolean
  return char ~= "" and (string.match(char, "[%w_]") ~= nil or (string.byte(char) :: number) >= 0x80)
end

-- The member ids `text` mentions, in the order they come, each once.
function mentions.ids(text: string): { string }
  local ids: { string } = {}
  local seen: { [string]: boolean } = {}
  for id in string.gmatch(text, TOKEN) do
    if not seen[id] then
      seen[id] = true
      table.insert(ids, id)
    end
  end
  return ids
end

-- `text` with each reference written `@Name`: the name `nameOf` gives, or the id when it gives none.
function mentions.render(text: string, nameOf: (id: string) -> string?): string
  return (string.gsub(text, TOKEN, function(id: string): string
    return `@{nameOf(id) or id}`
  end))
end

-- `text` with each `@Name` of a candidate made a reference: the longest name that fits wins, so `@Ada Lovelace` is Ada
-- Lovelace and not Ada. A reference already in the text is left as it is.
local function referenced(text: string, candidates: { Candidate }): string
  local ordered = table.clone(candidates)
  table.sort(ordered, function(a: Candidate, b: Candidate): boolean
    return #a.name > #b.name
  end)
  local out: { string } = {}
  local from = 1
  while true do
    local at = string.find(text, "@", from, true)
    if not at then
      table.insert(out, string.sub(text, from))
      break
    end
    local before = if at > 1 then string.sub(text, at - 1, at - 1) else ""
    local close = if before == "<" then string.find(text, ">", at, true) else nil
    if close then
      -- a reference: kept whole
      table.insert(out, string.sub(text, from, close))
      from = close + 1
    else
      local found: Candidate? = nil
      if not wordy(before) then
        for _, candidate in ordered do
          local name = candidate.name
          local piece = string.sub(text, at + 1, at + #name)
          if
            name ~= ""
            and string.lower(piece) == string.lower(name)
            and not wordy(string.sub(text, at + #name + 1, at + #name + 1))
          then
            found = candidate
            break
          end
        end
      end
      if found then
        table.insert(out, string.sub(text, from, at - 1))
        table.insert(out, `<@{found.id}>`)
        from = at + 1 + #found.name
      else
        table.insert(out, string.sub(text, from, at))
        from = at + 1
      end
    end
  end
  return table.concat(out)
end

-- The text a message keeps, and the member ids it mentions: each `@Name` of a candidate made a reference, and a
-- reference to anyone `mentionable` refuses written `@Name` (or `@id` when `nameOf` knows no name), so only real
-- mentions stay references.
function mentions.resolve(
  text: string,
  candidates: { Candidate },
  mentionable: (id: string) -> boolean,
  nameOf: (id: string) -> string?
): (string, { string })
  local kept = string.gsub(referenced(text, candidates), TOKEN, function(id: string): string
    if mentionable(id) then
      return `<@{id}>`
    end
    return `@{nameOf(id) or id}`
  end)
  return kept, mentions.ids(kept)
end

return mentions
