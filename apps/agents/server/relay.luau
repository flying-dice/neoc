--!strict
-- What another app hears of a chat it asked an agent in (`ask_agent`): the agent's activity as it changes, the text
-- of its answer as it comes, and the end of the turn, as the public notifications `agent_activity`, `agent_text` and
-- `agent_turn`. Only a chat that another app started or continued is heard (the thread keeps which app, `asked_by`); a
-- person's own chats stay private, and the window hears them as it always did (timeline.luau).
--
-- The answer is the text the agent said in the chat's last turn: its text items after the last thing said to it, a
-- blank line between two of them (what came between them, a tool call say, is not text). `agent_text` sends it piece by
-- piece in that order, the blank line too, so the pieces put together are what `answer` reads from the database.
local codec = require("./codec")
local strings = require("lib:text")
local db = app.db

export type Activity = "reading" | "thinking" | "tool" | "writing" | "waiting"
export type Outcome = "complete" | "stopped" | "failed"

-- what is said between two text items of one answer
local BETWEEN = "\n\n"
-- The most bytes of JSON one notification of ours takes: the host refuses more than 64 KiB (as timeline.luau has it).
local MAX_NOTIFICATION = 60 * 1024
-- The most bytes of text tried in one `agent_text`: JSON may write a character as up to six bytes, so a piece this
-- size fits whatever it holds, and a larger one is tried and halved when it does not.
local PIECE = 32 * 1024
-- The longest error told, in characters: an agent's own error message may be any length.
local MAX_ERROR = 2000
-- The longest detail of an activity told, in characters: a tool call's title may be a whole command.
local MAX_DETAIL = 200

-- A turn another app hears: the activity it was last told (and its detail), the item whose text it was told last,
-- and whether it was told any of the answer yet.
type Heard = { activity: Activity?, detail: string?, item: number?, said: boolean }
local heard: { [string]: Heard } = {}

local relay = {}

-- The turn starting in `chat` is heard when another app asked in the chat.
function relay.begin(chat: string)
  local row = db:one("select asked_by from threads where id = :id", { id = chat })
  if row and row.asked_by then
    heard[chat] = { said = false }
  else
    heard[chat] = nil
  end
end

-- The agent in `chat` is doing something else now: told once per change, never per piece of text.
function relay.activity(chat: string, activity: Activity, detail: string?)
  local turn = heard[chat]
  if not turn then
    return
  end
  detail = if detail then strings.clip(detail, MAX_DETAIL, "…") else nil
  if turn.activity == activity and turn.detail == detail then
    return
  end
  turn.activity, turn.detail = activity, detail
  RPC.send_notification("agent_activity", { chat = chat, activity = activity, detail = detail })
end

-- `text` in pieces of whole characters whose notification for `chat` fits in what the host takes.
local function pieces(chat: string, text: string): { string }
  local list: { string } = {}
  local at = 1
  while at <= #text do
    local size = PIECE
    while true do
      local cut = math.min(at + size - 1, #text)
      -- never inside a character: a byte 0x80 to 0xBF goes on with the one before it
      while cut < #text and cut > at do
        local next = string.byte(text, cut + 1) :: number
        if next < 0x80 or next >= 0xC0 then
          break
        end
        cut -= 1
      end
      local piece = string.sub(text, at, cut)
      if size <= 64 or #codec.encode { chat = chat, text = piece } <= MAX_NOTIFICATION then
        table.insert(list, piece)
        at = cut + 1
        break
      end
      size //= 2
    end
  end
  return list
end

-- Text the agent added to its answer in `chat`, to the text item `item`.
function relay.text(chat: string, item: number, text: string)
  local turn = heard[chat]
  if not turn or text == "" then
    return
  end
  if turn.said and turn.item ~= item then
    text = BETWEEN .. text
  end
  turn.said, turn.item = true, item
  for _, piece in pieces(chat, text) do
    RPC.send_notification("agent_text", { chat = chat, text = piece })
  end
end

-- An error as it is told: a long one is cut.
function relay.clip(problem: string): string
  return strings.clip(problem, MAX_ERROR, "…")
end

-- The turn in `chat` is over, however it ended: an app that asked in the chat is told how.
function relay.over(chat: string, outcome: Outcome, problem: string?)
  if not heard[chat] then
    return
  end
  heard[chat] = nil
  RPC.send_notification("agent_turn", { chat = chat, outcome = outcome, error = problem })
end

-- The text the agent said in the chat's last turn: what `agent_text` told, put together.
function relay.answer(chat: string): string
  local said: { string } = {}
  for _, row in
    db:all(
      [[select text from items
        where thread_id = :c and kind = 'assistant' and name = '' and text <> ''
          and id > (select coalesce(max(id), 0) from items where thread_id = :c and kind = 'user')
        order by id]],
      { c = chat }
    )
  do
    table.insert(said, row.text)
  end
  return table.concat(said, BETWEEN)
end

return relay
