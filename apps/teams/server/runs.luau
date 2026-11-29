--!strict
-- An agent answering a mention in a channel: a run. Each is the Agents app's agent asked (`ask_agent`) in the one chat
-- the channel keeps with it, so the agent keeps its session there and a person can open that chat in Agents. The
-- agent's answer is a message of the channel, by the agent, filled from `agent_text` as it is written and finished
-- from `agent_answer` when `agent_turn` says the turn is over. A run that is stopped keeps what was said, marked
-- stopped; one that fails (the agent refused, could not be reached, failed on the way) leaves an error row, which can
-- be tried again. A failure never holds up the channel.
--
-- What each agent is doing is kept here, in memory, never in the database: the runs going on now, with their activity,
-- which `_open` answers with and `_activity` tells the open windows of as it changes.
--
-- The first of what the Agents app says of a new chat can come before `ask_agent` has answered with it: what is heard
-- of a chat nobody knows yet is kept while an `ask_agent` is on its way, and played to its run once it answers.
local members = require("./members")
local mentions = require("./mentions")
local store = require("./store")
local task = require("std:task")
local text = require("lib:text")
local tracing = require("lib:tracing")

local runs = {}

type Event = { name: "activity" | "text" | "turn", params: { [string]: any } }

-- A run going on: who started it, its chat (the one the channel keeps with the agent until `ask_agent` answers with the
-- one it is asked in), what the agent is doing, the answer's message once it has text, and what was heard of it that
-- is still to be played.
export type Live = {
  id: number,
  channel: number,
  agent: string,
  message: number,
  started_by: string,
  chat: string?,
  activity: teams_Activity,
  detail: string?,
  answer: number?,
  -- `ask_agent` has answered: from then on a stop is the Agents app's to make (`stop_agent`)
  asked: boolean,
  -- it was asked to stop before `ask_agent` answered: it is stopped as soon as it has, and is never asked when the stop
  -- came before the ask went
  stopping: boolean,
  -- its end is being written: it is listed until its answer is as it ended
  ending: boolean,
  queue: { Event },
  playing: boolean,
  -- watches in a row with nothing heard of it
  quiet: number,
}

local live: { [number]: Live } = {}
local byChat: { [string]: Live } = {}
-- what was heard of chats no run knows yet, while an `ask_agent` for a new chat is on its way
local early: { [string]: { Event } } = {}
local asking = 0

-- What a run is refused with while the same agent is still answering in the channel: the Agents app's own words.
local BUSY = "The agent is still answering."
-- The most of a channel's earlier messages a run is told, and in how many characters.
local CONTEXT = 30
local CONTEXT_CHARS = 9000
local LINE_CHARS = 1500
-- The longest message a run is asked with, in characters: `ask_agent` takes 20000.
local MESSAGE_CHARS = 8000
-- Seconds between two looks at the runs nothing was heard of: an `agent_turn` that never came (the Agents app
-- stopped, say) does not leave a run going for ever.
local WATCH = 10
-- The most kept of a chat nobody knows yet: its end is always kept, and `agent_answer` has the whole answer.
local EARLY_MAX = 200

-- ---- telling the windows -----------------------------------------------------------------------------------------

-- The runs of a channel going on now, as the window shows them.
function runs.of(channel: number): { teams_Run }
  local list: { teams_Run } = {}
  for _, run in live do
    if run.channel == channel then
      table.insert(list, {
        id = run.id,
        channel = run.channel,
        agent = run.agent,
        started_by = run.started_by,
        message = run.message,
        activity = run.activity,
        detail = run.detail,
      })
    end
  end
  table.sort(list, function(a: teams_Run, b: teams_Run): boolean
    return a.id < b.id
  end)
  return list
end

local function announce(channel: number)
  RPC.send_notification("_activity", { channel = channel, runs = runs.of(channel) })
end

-- ---- the end of a run --------------------------------------------------------------------------------------------

-- The run is over, however it ended. Its answer is finished from what the Agents app says it said (`agent_answer`),
-- marked stopped or failed when it was; a failure leaves an error row; the people the answer mentions are told.
local function close(run: Live, outcome: string, problem: string?)
  local said: string? = nil
  local chat = run.chat
  if chat then
    local read: agents_AgentAnswerResult? = RPC.send_request("agents", "agent_answer", { chat = chat })
    -- a chat already busy again is another turn's: what was heard is this one's answer
    if read and not read.busy then
      said = read.answer
      problem = problem or read.error
    end
  end
  local current = if run.answer then store.message(run.answer) else nil
  local answer = said or (if current then current.text else "")

  local directory = members.directory()
  local kept, ids = members.resolve(directory, run.channel, answer)
  local state: store.State = if outcome == "complete"
    then "done"
    elseif outcome == "stopped" then "stopped"
    else "failed"
  if run.answer then
    store.settle(run.answer, kept, ids, state)
  elseif kept ~= "" or outcome == "stopped" then
    -- an answer with no text yet is posted now: what it said, or that it was stopped before it said anything
    local made = store.post(
      run.channel,
      { author = run.agent, by = "agent", text = kept, mentions = ids, state = state, run = run.id }
    )
    run.answer = made
    store.runAnswer(run.id, made)
  end
  local why = if outcome == "failed" then problem or "The agent's turn failed." else nil
  if why then
    store.post(run.channel, { author = run.agent, by = "agent", kind = "failure", text = why, run = run.id })
    tracing.warn(
      "an agent could not answer in a channel",
      { error = why, channel = run.channel, agent = run.agent, run = run.id }
    )
  end
  store.endRun(run.id, outcome, why)

  local channel = store.channelRow(run.channel)
  if channel and kept ~= "" then
    members.tell(directory, channel.name, run.agent, kept, ids)
  end
end

-- End a run: it is listed until its answer is as it ended, so a window never sees it gone with its answer still being
-- written; then it goes, whatever happened on the way.
local function finish(run: Live, outcome: string, problem: string?)
  if live[run.id] ~= run or run.ending then
    return
  end
  run.ending = true
  -- nothing more of its chat is its
  if run.chat and byChat[run.chat] == run then
    byChat[run.chat] = nil
  end
  local ok, err = pcall(function(): string?
    close(run, outcome, problem)
    return nil
  end)
  if not ok then
    tracing.error("an agent's answer could not be finished", { error = tostring(err), run = run.id })
  end
  live[run.id] = nil
  announce(run.channel)
  RPC.send_notification("_changed", { channel = run.channel })
end

-- ---- what the Agents app says ------------------------------------------------------------------------------------

-- Play what was heard of a run, in the order it was heard: one at a time, as writing an answer's text waits on the
-- database, and the next piece must not overtake it.
local function play(run: Live)
  if run.playing then
    return
  end
  run.playing = true
  while #run.queue > 0 and live[run.id] == run do
    local event = table.remove(run.queue, 1) :: Event
    local ok, err = pcall(function(): string?
      local params = event.params
      if event.name == "activity" then
        run.activity = params.activity
        run.detail = params.detail
        announce(run.channel)
      elseif event.name == "text" then
        local piece: string = params.text
        if piece == "" then
          return nil
        elseif run.answer then
          store.append(run.answer, piece)
          RPC.send_notification("_piece", { channel = run.channel, message = run.answer, text = piece })
        else
          local id =
            store.post(run.channel, { author = run.agent, by = "agent", text = piece, state = "writing", run = run.id })
          run.answer = id
          store.runAnswer(run.id, id)
          RPC.send_notification("_posted", { channel = run.channel, message = store.message(id) :: teams_Message })
        end
      else
        finish(run, params.outcome, params.error)
      end
      return nil
    end)
    if not ok then
      tracing.error("an agent's answer could not be kept", { error = tostring(err), run = run.id, chat = run.chat })
    end
  end
  run.playing = false
end

-- What was heard of a run, played in a task of its own: a listener never waits on the Agents app it hears.
local function hand(run: Live, event: Event)
  run.quiet = 0
  table.insert(run.queue, event)
  if not run.playing then
    task.spawn(play, run)
  end
end

local function hear(name: "activity" | "text" | "turn", params: { [string]: any })
  local chat: string = params.chat
  local run = byChat[chat]
  if run then
    hand(run, { name = name, params = params })
  elseif asking > 0 then
    -- perhaps the chat an `ask_agent` on its way is about to answer with: kept until it has
    local kept = early[chat] or {}
    early[chat] = kept
    if name == "turn" or #kept < EARLY_MAX then
      table.insert(kept, { name = name, params = params })
    end
  end
end

-- The Agents app tells every app what an agent does in a chat an app asked in: only the runs' own chats are heard.
RPC.on_notification("agents", "agent_activity", function(params: agents_AgentActivityParams)
  hear("activity", params :: any)
end)
RPC.on_notification("agents", "agent_text", function(params: agents_AgentTextParams)
  hear("text", params :: any)
end)
RPC.on_notification("agents", "agent_turn", function(params: agents_AgentTurnParams)
  hear("turn", params :: any)
end)

-- ---- watching for an end that never came -------------------------------------------------------------------------

local watching = false

local function watch()
  if watching then
    return
  end
  watching = true
  task.spawn(function()
    while next(live) ~= nil do
      task.wait(WATCH)
      for _, run in table.clone(live) do
        run.quiet += 1
        -- only a run that was asked has a turn to end: until then its chat is the one the channel keeps
        if run.asked and run.chat and run.quiet >= 2 and not run.playing then
          local read: agents_AgentAnswerResult?, err = RPC.send_request("agents", "agent_answer", { chat = run.chat })
          if live[run.id] == run and run.quiet >= 2 then
            if read and not read.busy and read.outcome then
              hand(run, { name = "turn", params = { chat = run.chat, outcome = read.outcome, error = read.error } })
            elseif err and string.find(err.message, "There is no such chat", 1, true) then
              hand(run, {
                name = "turn",
                params = { chat = run.chat, outcome = "failed", error = "Its chat was deleted in Agents." },
              })
            end
          end
        end
      end
    end
    watching = false
  end)
end

-- ---- the start of a run ------------------------------------------------------------------------------------------

-- What the agent is asked: a short preface that names the channel and who asked, the channel's messages since its
-- last run there that reached it (at most 30, as "Name: text" lines), then the message that mentions it.
local function prompt(run: Live): string
  local directory = members.directory()
  local function nameOf(id: string): string?
    return members.nameOf(directory, id)
  end
  local channel = store.channelRow(run.channel)
  local name = if channel then channel.name else "a channel"
  local asked = store.message(run.message)
  local author = if asked then nameOf(asked.author) or asked.author else "Someone"
  local agent = nameOf(run.agent) or "an agent"

  local since = store.answeredUpTo(run.channel, run.agent, run.message)
  local earlier = store.between(run.channel, since, run.message, CONTEXT, run.agent)
  local lines: { string } = {}
  local room = CONTEXT_CHARS
  for i = #earlier, 1, -1 do
    local said = earlier[i]
    local line =
      `{nameOf(said.author) or said.author}: {text.clip(mentions.render(said.text, nameOf), LINE_CHARS, "…")}`
    if #line > room then
      break
    end
    room -= #line
    table.insert(lines, 1, line)
  end

  local parts = {
    `You are {agent}, in #{name}, a channel of the Teams app where the people of this host and their agents talk. `
      .. `{author} mentioned you there. Your answer is posted in #{name} as you write it.`,
  }
  if #lines > 0 then
    local heading = if since == 0
      then `What was said in #{name} before:`
      else `What was said in #{name} since you last answered there:`
    table.insert(parts, `{heading}\n{table.concat(lines, "\n")}`)
  end
  local message = if asked then text.clip(mentions.render(asked.text, nameOf), MESSAGE_CHARS, "…") else ""
  table.insert(parts, `{author}'s message to you:\n{author}: {message}`)
  return table.concat(parts, "\n\n")
end

local function askAgents(
  run: Live,
  chat: string?,
  said: string,
  title: string
): (agents_AskAgentResult?, vos_rpc_RequestError?)
  if not chat then
    asking += 1
  end
  local asked: agents_AskAgentResult?, err = RPC.send_request(
    "agents",
    "ask_agent",
    { agent = run.agent, text = said, chat = chat, title = if chat then nil else title }
  )
  if not chat then
    asking -= 1
  end
  return asked, err
end

-- A run stopped before its agent was asked ends here, stopped with nothing said: the agent is not asked, and nothing
-- of the chat it would have been asked in is its.
local function stoppedUnasked(run: Live): boolean
  if not run.stopping then
    return false
  end
  if run.chat and byChat[run.chat] == run then
    byChat[run.chat] = nil
  end
  run.chat = nil
  finish(run, "stopped")
  return true
end

-- Ask the agent, in the channel's chat with it (a new one for its first run), and hear its turn.
local function ask(run: Live)
  local said = prompt(run)
  local channel = store.channelRow(run.channel)
  local title = `#{if channel then channel.name else "channel"} in Teams`
  if stoppedUnasked(run) then
    return
  end
  local chat = run.chat
  if chat then
    byChat[chat] = run
  end
  local asked, err = askAgents(run, chat, said, title)
  if not asked and chat and err and string.find(err.message, "There is no such chat", 1, true) then
    -- the chat the channel kept was deleted in Agents: the run goes on in a new one
    if byChat[chat] == run then
      byChat[chat] = nil
    end
    store.keepChat(run.channel, run.agent, nil)
    run.chat, chat = nil, nil
    if stoppedUnasked(run) then
      return
    end
    asked, err = askAgents(run, nil, said, title)
  end
  if not asked then
    if chat and byChat[chat] == run then
      byChat[chat] = nil
    end
    -- the chat was not asked in: what it said last is another run's
    run.chat = nil
    if asking == 0 then
      table.clear(early)
    end
    finish(run, "failed", if err then err.message else "The Agents app did not answer.")
    return
  end
  local into = asked.chat
  run.chat = into
  run.asked = true
  byChat[into] = run
  store.runChat(run.id, into)
  if store.hasAgent(run.channel, run.agent) then
    store.keepChat(run.channel, run.agent, into)
  end
  local heard: { Event } = early[into] or {}
  early[into] = nil
  if asking == 0 then
    table.clear(early)
  end
  for _, event in heard do
    table.insert(run.queue, event)
  end
  play(run)
  if run.stopping and live[run.id] == run then
    RPC.send_request("agents", "stop_agent", { chat = into })
  end
  watch()
end

-- Start a run: `agent` answers `message` of `channel`, started by the person `by`. Answers with the run's id. One
-- agent answers one message at a time in a channel: a second run while the first goes on fails as the Agents app
-- would refuse it, with an error row.
function runs.start(channel: number, agent: string, message: number, by: string): number
  local id = store.addRun(channel, agent, message, by)
  local run: Live = {
    id = id,
    channel = channel,
    agent = agent,
    message = message,
    started_by = by,
    chat = store.chatOf(channel, agent),
    activity = "reading",
    detail = nil,
    answer = nil,
    asked = false,
    stopping = false,
    ending = false,
    queue = {},
    playing = false,
    quiet = 0,
  }
  local busy = false
  for _, other in live do
    busy = busy or (other.channel == channel and other.agent == agent)
  end
  live[id] = run
  if busy then
    run.chat = nil
    finish(run, "failed", BUSY)
    return id
  end
  announce(channel)
  task.spawn(function()
    local ok, err = pcall(function(): string?
      ask(run)
      return nil
    end)
    if not ok then
      tracing.error("an agent could not be asked", { error = tostring(err), run = id })
      finish(run, "failed", "The agent could not be asked.")
    end
  end)
  return id
end

-- The run `id` while it goes on.
function runs.live(id: number): Live?
  return live[id]
end

-- Stop a run: the agent is asked to stop, and what it said so far stays, marked stopped. `false` when it is not going.
function runs.stop(id: number): boolean
  local run = live[id]
  if not run then
    return false
  end
  local chat = run.chat
  if not run.asked or not chat then
    -- `ask_agent` has not answered yet (the chat may be the one the channel keeps, not yet asked in): it is stopped
    -- once it has, or not asked at all
    run.stopping = true
    return true
  end
  local _stopped, err = RPC.send_request("agents", "stop_agent", { chat = chat })
  if err then
    -- the Agents app cannot be told: its turn will not be heard of again
    hand(run, { name = "turn", params = { chat = chat, outcome = "stopped" } })
  end
  return true
end

-- Stop every run of a channel going on, or every run of one agent there.
function runs.stopIn(channel: number, agent: string?)
  for id, run in table.clone(live) do
    if run.channel == channel and (agent == nil or run.agent == agent) then
      runs.stop(id)
    end
  end
end

-- Nothing outlives the backend: a run that was going when it last stopped failed, with an error row to try it again.
function runs.recover()
  for _, run in store.unfinished() do
    local why = "Teams stopped before the agent finished."
    if run.answer then
      local answer = store.message(run.answer)
      if answer and answer.state == "writing" then
        store.settle(run.answer, answer.text, answer.mentions, "failed")
      end
    end
    store.post(run.channel, { author = run.agent, by = "agent", kind = "failure", text = why, run = run.id })
    store.endRun(run.id, "failed", why)
  end
end

return runs
