--!strict
-- The Agents app's backend: the agents the person added (roster.luau), the chats with them, and the agent's turn in a
-- chat (turn.luau). An agent speaks the Agent Client Protocol (ACP): each chat is an ACP session of the agent's, on a
-- connection the backend keeps while the chat is in use (link.luau). How the connection is made is the agent's type
-- (transport.luau): a WebSocket to a remote agent's address, the standard streams of a container of the chat's own
-- (sandbox.luau, on the container framework `vos:docker`, from an image the Containers app built or pulled), or those
-- of a program run on this machine. Everything is the app's own: the agents, chats and items are in its database, and a
-- token is in the keychain. A container agent's skills are the Skills app's (skills.luau), and a keychain item a
-- variable takes its value from is listed by the Keychain app.
--
-- It serves on the RPC bus through the global `RPC`, typed by the generated `types/vos.d.luau`. The page's methods are
-- private (`_agents`, `_send`, ...). Three are public, for another app and as tools for an agent: `ask_agent` says
-- something to an agent (the member `agents:<id>` the app provides) in a new chat or one it asked in before,
-- `stop_agent` stops its turn, and `agent_answer` reads what it answered and how its turn ended. The app gives an agent
-- that takes them the tools of the apps that are running, over the host's MCP endpoint (link.luau).
--
-- A turn: `_send` (or `ask_agent`) stores what was said, answers at once, and leaves a task running the agent's turn.
-- What the agent says and does reaches the open window as `_item` notifications (a whole item, new or changed) and
-- `_piece` notifications (text added to an item), or, when that is more than a notification may hold, an
-- `_item_changed` notification: the window reads that item with `_read_item`. A `_turn` notification says the turn is
-- over (complete, stopped or failed), and the chat keeps how. A window that missed some reads the chat again with
-- `_open`. A permission the agent asks for during its turn is answered with `_answer`, and the turn goes on. A
-- conversation carries a long chat's newest items; the window reads the earlier ones with `_earlier`, a stretch at a
-- time, as the person scrolls back to them. A chat
-- another app asked in is heard by every app too (relay.luau): `agent_activity` when what the agent does changes,
-- `agent_text` with the text of its answer as it comes, and `agent_turn` when the turn is over.
--
-- The chats are the workspace's: every member sees them all. A chat keeps who started it, and each thing a person says
-- in one who said it, by member id (`started_by`, an item's `sender`); the window looks the names up itself
-- (`vos.members`). A call from another app keeps nobody, and the chat keeps the app instead (`asked_by`).
local codec = require("./codec")
local docker = require("vos:docker")
local images = require("./images")
local link = require("./link")
local relay = require("./relay")
local roster = require("./roster")
local sandbox = require("./sandbox")
local skills = require("./skills")
local strings = require("lib:text")
local task = require("std:task")
local tracing = require("lib:tracing")
local timeline = require("./timeline")
local turn = require("./turn")
local db = app.db

db:migrate {
  [1] = [[
    create table threads (
      id text primary key default (lower(hex(randomblob(8)))),
      agent_id text not null,
      agent_name text not null,
      title text not null default 'New chat',
      updated_at text not null default (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    );
    create index threads_by_use on threads(updated_at desc, id desc);
  ]],
  [2] = [[
    create table messages (
      id integer primary key,
      thread_id text not null,
      role text not null,
      text text not null default '',
      done integer not null default 1
    );
    create index messages_by_thread on messages(thread_id, id);
  ]],
  -- AG-UI agents replace the built-in one: its chats were with an agent that is gone, and go with it
  [3] = [[
    drop table messages;
    delete from threads;
    alter table threads add column state text not null default '';
    create table agents (
      id text primary key,
      name text not null,
      url text not null,
      has_token integer not null default 0
    );
    create table items (
      id integer primary key,
      thread_id text not null,
      kind text not null,
      key text not null default '',
      name text not null default '',
      text text not null default '',
      data text not null default '',
      done integer not null default 1
    );
    create index items_by_thread on items(thread_id, id);
    create index items_by_key on items(thread_id, kind, key);
  ]],
  -- ACP agents replace the AG-UI ones: an AG-UI chat cannot go on with an ACP agent, so the agents go and their chats
  -- with them. An agent has the folder its sessions work in, and a chat the ACP session it is. The tokens of the agents
  -- that go are listed to be forgotten: the keychain is not in the database.
  [4] = [[
    create table forgotten_tokens as select id from agents where has_token = 1;
    delete from items;
    delete from threads;
    delete from agents;
    alter table agents add column folder text not null default '/';
    alter table threads drop column state;
    alter table threads add column session text not null default '';
  ]],
  -- an agent's picture: a `data:` URL, or empty for none
  [5] = [[
    alter table agents add column avatar text not null default '';
  ]],
  -- a chat is made by the first thing said in it: the ones opened and left empty go
  [6] = [[
    delete from threads where not exists (select 1 from items where items.thread_id = threads.id);
  ]],
  -- an agent has a type: the agents there are remote ones, and keep their chats. A container agent has an image, a
  -- command, a skills folder and the names of the skills it uses; a program agent a command; both an environment.
  -- Every agent may have MCP servers. A chat with a container agent may have a container (and a volume) in Docker,
  -- and the folder its sessions start in, there.
  [7] = [[
    alter table agents add column kind text not null default 'remote';
    alter table agents add column command text not null default '[]';
    alter table agents add column image text not null default '';
    alter table agents add column skills_dir text not null default '';
    alter table agents add column skills text not null default '[]';
    alter table agents add column env text not null default '[]';
    alter table agents add column mcp text not null default '[]';
    alter table threads add column sandbox integer not null default 0;
    alter table threads add column workdir text not null default '';
    create index threads_by_agent on threads(agent_id);
  ]],
  -- who started a chat, and who said each thing a person said in one, by member id. Null for nobody: a chat or a
  -- message from before these were kept, and everything the agent says.
  [8] = [[
    alter table threads add column started_by text;
    alter table items add column sender text;
  ]],
  -- the app that asked an agent in a chat (`ask_agent`), whose chat every app then hears (relay.luau); and how the
  -- chat's last turn ended (null while one runs), with why when it failed. The chats there ended theirs.
  [9] = [[
    alter table threads add column asked_by text;
    alter table threads add column outcome text;
    alter table threads add column failure text;
    update threads set outcome = 'complete';
  ]],
}

-- the tokens of the agents migration 4 removed
if db:one("select 1 as found from sqlite_master where type = 'table' and name = 'forgotten_tokens'") then
  for _, row in db:all("select id from forgotten_tokens") do
    roster.forget(row.id)
  end
  db:exec("drop table forgotten_tokens")
end

-- no turn outlives the backend: what was still coming when it last stopped is as long as it will get, a question the
-- agent asked in it has no turn to go back to, and the turn ended there
db:exec("update items set done = 1 where done = 0")
db:exec(
  "update threads set outcome = 'failed', failure = :f where outcome is null",
  { f = "The Agents app stopped before the agent finished its turn." }
)

-- the turn in progress in each chat, the task running it, and the last item of the chat when it began
type Running = { task: any, turn: turn.Turn, since: number }
local running: { [string]: Running } = {}

-- Seconds an agent has to end its turn after it is asked to stop; one that does not is disconnected.
local STOP_GRACE = 10

local TITLE_MAX = 48

-- the first message names the chat; later messages only move it to the top
local function titleOf(text: string): string
  local line = strings.trim(string.match(strings.trim_start(text), "^[^\n]*") or "")
  return if line == "" then "New chat" else strings.clip(line, TITLE_MAX, "…")
end

-- who made a call, as the member to keep: the person or the agent. Another app is no member: nothing is kept for it.
local function memberOf(ctx: vos_app_Context): string?
  return if ctx.actor.kind == "app" then nil else ctx.actor.id
end

local CHAT = "select id, title, agent_id, agent_name, updated_at, started_by from threads"

local function chatOf(row: { [string]: any }): agents_Chat
  return {
    id = row.id,
    title = row.title,
    agent = row.agent_name,
    agent_id = row.agent_id,
    updated = row.updated_at,
    started_by = row.started_by,
  }
end

local function chats(): { agents_Chat }
  local list: { agents_Chat } = {}
  for _, row in db:all(`{CHAT} order by updated_at desc, id desc limit 200`) do
    table.insert(list, chatOf(row))
  end
  return list
end

-- whether the agent asked something in the chat that has no answer yet
local function asking(chat: string): boolean
  return db:one(
    "select 1 as found from items where thread_id = :c and kind = 'permission' and done = 0 limit 1",
    { c = chat }
  ) ~= nil
end

local function conversation(id: string): agents_Conversation?
  local row = db:one(`{CHAT} where id = :id`, { id = id })
  if not row then
    return nil
  end
  local items, earlier = timeline.items(id)
  return {
    chat = chatOf(row),
    items = items,
    earlier = earlier,
    busy = running[id] ~= nil,
    waiting = asking(id),
    holding = link.holding(id),
  }
end

local function touch(chat: string, title: string?)
  db:exec(
    [[update threads
      set title = case when title = 'New chat' and :t <> '' then :t else title end,
          updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
      where id = :id]],
    { t = title or "", id = chat }
  )
end

-- a connection closed with background work in it is said in the chat: the page reads the chat again
link.watch(function(chat: string)
  RPC.send_notification("_turn", { chat = chat })
end)

local function busy(chat: string): boolean
  return running[chat] ~= nil
end

-- the turn in `chat` is over, however it ended: stopped by the person, failed when it said an error, or complete. The
-- chat keeps how, and says so.
local function finish(chat: string, mine: Running)
  timeline.settle(chat)
  if running[chat] == mine then
    running[chat] = nil
    link.rest(chat)
  end
  local outcome: relay.Outcome, problem: string? = "complete", nil
  if mine.turn.stopped then
    outcome = "stopped"
  else
    local failed = db:one(
      "select text from items where thread_id = :c and kind = 'error' and id > :since order by id desc limit 1",
      { c = chat, since = mine.since }
    )
    if failed then
      outcome, problem = "failed", relay.clip(failed.text)
    end
  end
  db:exec(
    "update threads set outcome = :o, failure = nullif(:f, '') where id = :id",
    { o = outcome, f = problem or "", id = chat }
  )
  RPC.send_notification("_turn", { chat = chat })
  relay.over(chat, outcome, problem)
end

-- End the turn in `chat` here and now: its task is cancelled, and its connection closed.
local function halt(chat: string, mine: Running, why: string)
  mine.turn.stopped = true
  -- a cancelled task does not run again, so its own `finish` never happens: finish for it
  task.cancel(mine.task)
  link.drop(chat, why)
  finish(chat, mine)
end

-- The turn: on the chat's connection, made (or made again) as needed. A connection kept from an earlier turn may have
-- closed since (the agent's process ended): then it is made again, and the prompt sent once more.
local function converse(chat: string, agent: roster.Agent, text: string, current: turn.Turn)
  for _ = 1, 2 do
    local live, problem = link.attach(chat, agent)
    if not live then
      tracing.warn("could not reach the agent", { error = problem, chat = chat, agent = agent.id })
      timeline.add(chat, "error", { text = problem or "The agent could not be reached." })
      return
    end
    if current.stopped then
      return
    end
    if turn.take(chat, live, text, current, not live.fresh) ~= "lost" then
      return
    end
    link.drop(chat, link.CLOSED)
  end
end

-- Leave the agent's turn running in `chat`. Deferred: the caller has answered before the agent says anything.
local function begin(chat: string, agent: roster.Agent, text: string)
  local mine: Running = { task = nil, turn = { session = nil, stopped = false }, since = timeline.last(chat) }
  running[chat] = mine
  db:exec("update threads set outcome = null, failure = null where id = :id", { id = chat })
  relay.begin(chat)
  mine.task = task.defer(function()
    relay.activity(chat, "reading")
    local ok, problem = pcall(function(): string?
      converse(chat, agent, text, mine.turn)
      return nil
    end)
    if not ok then
      tracing.error("the agent's turn stopped", { error = tostring(problem), chat = chat })
      timeline.add(chat, "error", { text = `The agent's turn stopped: {tostring(problem)}` })
    end
    finish(chat, mine)
  end)
end

-- The chat can take a turn now: it exists, its agent does, and no turn is running. Otherwise the reason, in the
-- person's words.
local function ready(chat: string): (roster.Agent?, string?)
  local row = db:one("select agent_id from threads where id = :id", { id = chat })
  if not row then
    return nil, "There is no such chat."
  end
  if running[chat] then
    return nil, "The agent is still answering."
  end
  local agent = roster.find(row.agent_id)
  if not agent then
    return nil, "That agent was removed. Its chats can be read, but not continued."
  end
  return agent, nil
end

-- Say `text` in `chat`, or in a new chat with `with` (a chat is only made when something is said), and leave the
-- agent's turn running. `title` names a new chat (without one, the text does); `asker` is the app that asked, which
-- the chat then keeps (relay.luau). Returns the chat, or why nothing was said, in the person's words.
local function send(
  ctx: vos_app_Context,
  text: string,
  chat: string?,
  with: roster.Agent?,
  title: string?,
  asker: string?
): (string?, string?)
  text = strings.trim(text)
  if text == "" then
    return nil, "Write something first."
  end
  if not chat then
    if not with then
      return nil, "There is no such agent."
    end
    local made = db:exec(
      "insert into threads(agent_id, agent_name, started_by) values (:a, :n, nullif(:by, ''))",
      { a = with.id, n = with.name, by = memberOf(ctx) or "" }
    )
    chat = (db:one("select id from threads where rowid = :r", { r = made.last_insert_id }) :: { [string]: any }).id
  end
  local into = chat :: string
  local agent, problem = ready(into)
  if not agent then
    return nil, problem
  end
  if asker then
    db:exec("update threads set asked_by = :app where id = :id", { app = asker, id = into })
  end
  timeline.add(into, "user", { text = text, sender = memberOf(ctx) })
  touch(into, titleOf(if title and strings.trim(title) ~= "" then title else text))
  begin(into, agent, text)
  return into, nil
end

-- Stop the turn running in `chat`: the agent is asked to stop (its open questions are answered `cancelled`), and ends
-- its turn when it has; one that has not within STOP_GRACE is disconnected. What it said so far stays. `false` when no
-- turn is running.
local function stop(chat: string): boolean
  local mine = running[chat]
  if not mine then
    return false
  end
  -- the answer is stopped, which leaves work the agent started in the background going: that is stopped when the
  -- chat is idle, after the person confirmed it
  mine.turn.stopped = true
  local live = link.get(chat)
  local session = mine.turn.session
  if session and live and live.cx:send_notification { session_id = session.session_id } then
    task.delay(STOP_GRACE, function()
      if running[chat] == mine then
        link.drop(chat, link.STOPPED)
      end
    end)
  else
    -- nothing to ask yet (it is still connecting), or the asking failed: the turn ends here
    halt(chat, mine, link.STOPPED)
  end
  return true
end

-- The agent a member id names: `agents:<id>`, as the host's member directory lists the agents this app provides.
local MEMBER = `{app.id}:`
local function agentOf(member: string): roster.Agent?
  if string.sub(member, 1, #MEMBER) ~= MEMBER then
    return nil
  end
  return roster.find(string.sub(member, #MEMBER + 1))
end

-- Delete a chat and its items from the database; a container chat's container and volume are removed first.
local function forget(chat: string)
  db:tx(function()
    db:exec("delete from items where thread_id = :id", { id = chat })
    db:exec("delete from threads where id = :id", { id = chat })
    return nil
  end)
end

-- The longest name the host's member directory takes, in characters: a name here may be longer, and is cut.
local MEMBER_NAME_MAX = 60

-- Put every agent in the host's member directory, with its name and picture, so the shell and other apps know who
-- did what: an agent's tool calls are made as the member `agents:<id>`. The whole roster is given each time it
-- changes. A refusal leaves the roster as it is, and is logged.
local function provide()
  local agents: { vos_app_AgentProfile } = {}
  for _, agent in roster.all() do
    table.insert(agents, {
      id = agent.id,
      name = strings.truncate(agent.name, MEMBER_NAME_MAX),
      avatar = if agent.avatar ~= "" then agent.avatar else nil,
    })
  end
  local ok, err = pcall(function(): string?
    app.members.provide(agents)
    return nil
  end)
  if not ok then
    tracing.warn("could not give the host's member directory the agents", { error = tostring(err) })
  end
end

-- What the page gives of an agent, as roster.luau takes it.
local function fieldsOf(params: agents_AddAgentParams | agents_UpdateAgentParams): roster.Fields
  return {
    name = params.name,
    url = params.url,
    folder = params.folder,
    command = params.command,
    image = params.image,
    skills_dir = params.skills_dir,
    skills = params.skills,
    env = params.env,
    mcp = params.mcp,
  }
end

RPC.on_request("_agents", function(): agents_AgentsResult
  return roster.all()
end)

RPC.on_request("_add_agent", function(params: agents_AddAgentParams, ctx: vos_app_Context): agents_AddAgentResult
  local kind: roster.Kind = params.kind or "remote"
  if kind ~= "remote" and kind ~= "container" and kind ~= "program" then
    return ctx:fail("An agent is remote, a container or a program.")
  end
  local problem = roster.add(kind, fieldsOf(params), params.token, params.avatar)
  if problem then
    return ctx:fail(problem)
  end
  provide()
  return roster.all()
end)

RPC.on_request(
  "_update_agent",
  function(params: agents_UpdateAgentParams, ctx: vos_app_Context): agents_UpdateAgentResult
    local agent = roster.find(params.agent)
    if not agent then
      return ctx:fail("There is no such agent.")
    end
    local problem = roster.update(
      agent,
      fieldsOf(params),
      params.token,
      params.forget == true,
      params.avatar,
      params.remove_avatar == true
    )
    if problem then
      return ctx:fail(problem)
    end
    -- the next turn connects to the agent as it is now
    link.forget(agent.id, busy)
    provide()
    return roster.all()
  end
)

RPC.on_request(
  "_remove_agent",
  function(params: agents_RemoveAgentParams, ctx: vos_app_Context): agents_RemoveAgentResult
    local agent = roster.find(params.agent)
    if not agent then
      return ctx:fail("There is no such agent.")
    end
    local threads = db:all("select id, sandbox from threads where agent_id = :a", { a = agent.id })
    -- its turns end with it
    for _, row in threads do
      local mine = running[row.id]
      if mine then
        halt(row.id, mine, link.CHANGED)
      end
    end
    link.forget(agent.id, busy)
    -- a container agent's chats go with their containers and volumes: one Docker would not remove stays, with the
    -- agent. Its image is the Containers app's, and stays.
    if agent.kind == "container" then
      for _, row in threads do
        link.drop(row.id)
        if row.sandbox == 1 then
          local problem = sandbox.remove(row.id)
          if problem then
            return ctx:fail(problem)
          end
        end
        forget(row.id)
      end
    end
    roster.remove(agent)
    provide()
    return roster.all()
  end
)

RPC.on_request("_engine", function(): agents_EngineResult
  return docker.status()
end)

RPC.on_request("_connect", function(params: agents_ConnectParams, ctx: vos_app_Context): agents_ConnectResult
  local refused = docker.use(params.host)
  return if refused then ctx:fail(refused) else docker.status()
end)

-- The Keychain app's items, for a picker: it keeps them, and says which there are without their passwords.
RPC.on_request("_secrets", function(_params: {}, ctx: vos_app_Context): agents_SecretsResult
  local listed: keychain_ListKeychainItemsResult?, err = RPC.send_request("keychain", "list_keychain_items")
  if not listed then
    if err and err.kind == "not_found" then
      return ctx:fail("The Keychain app is not there: install it, or open it, to choose one of its items.")
    end
    return ctx:fail(`The Keychain app did not list its items: {if err then err.message else "it did not say why"}`)
  end
  local secrets: { agents_Secret } = {}
  for _, item in listed.items do
    table.insert(secrets, { service = item.service, account = item.account })
  end
  return secrets
end)

RPC.on_request("_skills", function(): agents_SkillsResult
  return skills.list()
end)

RPC.on_request("_images", function(): agents_ImagesResult
  return images.list()
end)

RPC.on_request("_chats", function(): agents_ChatsResult
  return chats()
end)

RPC.on_request("_open", function(params: agents_OpenParams, ctx: vos_app_Context): agents_OpenResult
  return conversation(params.chat) or ctx:fail("There is no such chat.")
end)

RPC.on_request("_read_item", function(params: agents_ReadItemParams, ctx: vos_app_Context): agents_ReadItemResult
  return timeline.item(params.chat, params.item) or ctx:fail("There is no such item in that chat.")
end)

RPC.on_request("_earlier", function(params: agents_EarlierParams, ctx: vos_app_Context): agents_EarlierResult
  if not db:one("select 1 as found from threads where id = :id", { id = params.chat }) then
    return ctx:fail("There is no such chat.")
  end
  local items, earlier = timeline.items(params.chat, params.before)
  return { items = items, earlier = earlier }
end)

-- A chat is made by the first thing said in it: a new one is `agent` instead of `chat`, so opening a chat and leaving
-- it unsaid leaves nothing behind.
RPC.on_request("_send", function(params: agents_SendParams, ctx: vos_app_Context): agents_SendResult
  local with = if not params.chat and params.agent then roster.find(params.agent) else nil
  local chat, problem = send(ctx, params.text, params.chat, with, nil, nil)
  if not chat then
    return ctx:fail(problem or "")
  end
  return conversation(chat) :: agents_Conversation
end)

-- Another app (or an agent) asks an agent something: in a new chat, or in a chat with that agent it goes on with. An
-- app that asks is the chat's from then on, and hears the agent answer (relay.luau).
RPC.on_request("ask_agent", function(params: agents_AskAgentParams, ctx: vos_app_Context): agents_AskAgentResult
  local with: roster.Agent? = nil
  if params.chat then
    local row = db:one("select agent_id from threads where id = :id", { id = params.chat })
    if not row then
      return ctx:fail("There is no such chat.")
    end
    if `{MEMBER}{row.agent_id}` ~= params.agent then
      return ctx:fail("That chat is with another agent.")
    end
  else
    with = agentOf(params.agent)
    if not with then
      return ctx:fail("There is no such agent.")
    end
  end
  local asker = if ctx.actor.kind == "app" then ctx.actor.id else nil
  local chat, problem = send(ctx, params.text, params.chat, with, params.title, asker)
  if not chat then
    return ctx:fail(problem or "")
  end
  return { chat = chat }
end)

RPC.on_request(
  "agent_answer",
  function(params: agents_AgentAnswerParams, ctx: vos_app_Context): agents_AgentAnswerResult
    local row = db:one("select outcome, failure from threads where id = :id", { id = params.chat })
    if not row then
      return ctx:fail("There is no such chat.")
    end
    return {
      busy = running[params.chat] ~= nil,
      answer = relay.answer(params.chat),
      outcome = row.outcome,
      error = row.failure,
    }
  end
)

RPC.on_request("_answer", function(params: agents_AnswerParams, ctx: vos_app_Context): agents_AnswerResult
  local chat = params.chat
  local mine = running[chat]
  local row = timeline.get(chat, params.item)
  local session = if mine then mine.turn.session else nil
  if not row or row.kind ~= "permission" or row.done or not session then
    return ctx:fail("That question is not open any more.")
  end
  local data = codec.decode(row.data) or {}
  local offered = false
  for _, option in data.options or {} do
    offered = offered or option.option_id == params.option
  end
  if not offered then
    return ctx:fail("The agent did not offer that answer.")
  end
  local answered = session:respond_permission(row.key, { outcome = "selected", option_id = params.option })
  if not answered then
    return ctx:fail("That question is not open any more.")
  end
  data.chosen = params.option
  timeline.set(chat, row.id, { data = codec.encode(data), done = true })
  return conversation(chat) :: agents_Conversation
end)

RPC.on_request("_stop", function(params: agents_StopParams, ctx: vos_app_Context): agents_StopResult
  local chat = params.chat
  if not stop(chat) and link.holding(chat) then
    -- nothing is being answered: the work held in the background is stopped for good (the page asked first), and
    -- the chat says so
    link.drop(chat, link.STOPPED)
  end
  return conversation(chat) or ctx:fail("There is no such chat.")
end)

-- `_stop` for a turn: work the agent started in the background goes on.
RPC.on_request("stop_agent", function(params: agents_StopAgentParams, ctx: vos_app_Context): agents_StopAgentResult
  if not db:one("select 1 as found from threads where id = :id", { id = params.chat }) then
    return ctx:fail("There is no such chat.")
  end
  return { stopped = stop(params.chat) }
end)

RPC.on_request("_remove_chat", function(params: agents_RemoveChatParams, ctx: vos_app_Context): agents_RemoveChatResult
  local chat = params.chat
  local mine = running[chat]
  if mine then
    mine.turn.stopped = true
    task.cancel(mine.task)
    running[chat] = nil
    db:exec("update threads set outcome = 'stopped' where id = :id", { id = chat })
    relay.over(chat, "stopped")
  end
  -- a program chat's program ends with its connection, a container chat's container stops
  link.drop(chat)
  local row = db:one("select sandbox from threads where id = :id", { id = chat })
  if row and row.sandbox == 1 then
    local problem = sandbox.remove(chat)
    if problem then
      return ctx:fail(problem)
    end
  end
  forget(chat)
  return chats()
end)

-- the agents are members of the host from the start
provide()
