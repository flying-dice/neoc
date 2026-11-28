--!strict
-- The connections to the agents: one per chat in use, with the chat's ACP session on it. A connection is made the way
-- the agent's type says (transport.luau) when the chat takes a turn, kept for the next, and closed once the chat has
-- been idle for a while: `acpd` runs an agent process for each connection, a container agent's container runs while
-- its chat is connected, and a program agent's program runs with its connection, and none is kept running for
-- nothing. Work an agent starts in the background lives in its process and ends with the connection, so a chat whose
-- agent has started some stays connected until the chat is closed, the agent changed or the person stops it, says so,
-- and says when the connection closed with that work possibly still running.
--
-- The session is given MCP servers: the agent's own (their headers and variables read from the keychain now; an HTTP
-- one only reaches an agent that takes MCP servers over HTTP) and, for an agent that takes them over HTTP, this
-- machine's tools: the vos MCP server at the host's `/mcp`, with a bearer token the app leases for the agent
-- (`app.tools.lease`), at the address this machine has on the way to the agent. The lease goes with the connection.
local env = require("std:env")
local roster = require("./roster")
local task = require("std:task")
local timeline = require("./timeline")
local tracing = require("lib:tracing")
local transport = require("./transport")
local db = app.db

-- Seconds a chat's connection stays open after its last turn, when the agent has started no work in the background.
-- The host's environment may set it (`VOS_AGENTS_IDLE`), which the journeys do to wait for it.
local IDLE = 300

-- the seconds the host's environment gives for `name` (from a second to a day), or `default`
local function seconds(name: string, default: number): number
  local value = env.var(name)
  local given = if value then tonumber(value) else nil
  return if given and given >= 1 and given <= 86400 then given else default
end
local idleFor = seconds("VOS_AGENTS_IDLE", IDLE)

-- A chat's connection: the session on it (once it is started), the agent it is to, how to close it, and the lease its
-- MCP server was given. `stale` when the agent was changed during a turn: the connection is closed when the turn is
-- over. `fresh` while its first turn runs. `background` once a turn of it ended with the agent's work in the background going (its
-- connection then stays open until the chat is closed, the agent is changed or the person stops it), `calls` the
-- background calls of the turn in progress that have started and not failed, and `told` once the chat has said so.
export type Live = {
  cx: vnd_agent_client_protocol_ConnectionTo,
  close: () -> (),
  session: vnd_agent_client_protocol_ActiveSession?,
  agent: string,
  lease: string?,
  idle: std_task_Task?,
  stale: boolean,
  fresh: boolean,
  background: boolean,
  calls: { [string]: boolean },
  told: boolean,
}

local lives: { [string]: Live } = {}
-- told when a connection that held background work is closed and the chat says so
local ended: ((chat: string) -> ())? = nil

local link = {}

-- what the chat says when a connection closes, for the reason, ahead of what became of the agent's background work
link.CHANGED = "The agent was changed or removed, so its connection was closed."
link.STOPPED = "You stopped the agent, so its connection was closed."
link.CLOSED = "The connection to the agent closed."
link.TOO_MUCH = "The agent sent more than a turn may hold, so its connection was closed."

-- the person's words for a failure of the socket to the agent or of ACP on it
link.sentence = transport.sentence

-- The chat's connection, when it has one.
function link.get(chat: string): Live?
  return lives[chat]
end

-- the connection has work the agent started in the background in it, or has a call that has started some
local function holds(live: Live): boolean
  return live.background or next(live.calls) ~= nil
end

-- The chat's connection is held for work the agent started in the background.
function link.holding(chat: string): boolean
  local live = lives[chat]
  return live ~= nil and holds(live)
end

-- `notify` is called with the chat when a connection that held background work is closed with a reason, and the chat
-- has said so.
function link.watch(notify: (chat: string) -> ())
  ended = notify
end

-- Close the chat's connection (and what goes with it: a container stops, a program ends), and end the lease its MCP
-- server was given. `why` is what the chat says of it when the agent had started work in the background, which ends
-- with the connection (nothing is said when no reason is given: the person closed it, or it failed and says so).
function link.drop(chat: string, why: string?)
  local live = lives[chat]
  if not live then
    return
  end
  lives[chat] = nil
  if why and holds(live) then
    -- what the person did (stopped it, changed the agent) is a change of state nobody else asked for
    local fields = { chat = chat, why = why }
    if why == link.STOPPED or why == link.CHANGED then
      tracing.info("the chat's connection closed with background work possibly running", fields)
    else
      tracing.warn("the chat's connection closed with background work possibly running", fields)
    end
    timeline.add(chat, "note", {
      text = `{why} Work the agent had started in the background, if it was still running, ended with it, and the agent will not report it.`,
    })
    if ended then
      ended(chat)
    end
  end
  if live.idle then
    task.cancel(live.idle)
  end
  live.close()
  if live.lease then
    app.tools.release(live.lease)
  end
end

-- The agent was changed or removed: its connections go, now or (for a chat whose turn is running) when the turn is
-- over. The next turn connects with what the agent is now.
function link.forget(agent: string, running: (chat: string) -> boolean)
  for chat, live in lives do
    if live.agent == agent then
      if running(chat) then
        live.stale = true
      else
        link.drop(chat, link.CHANGED)
      end
    end
  end
end

-- A background call of the chat's turn (`key` is its id) has a status: one that is running or done has started work
-- that ends with the connection, so the connection is kept once the turn is over. One that fails (a permission the
-- person denies, or a launch that did not happen) or is still waiting for its answer started nothing. A call that
-- fails after it launched cannot be told from one that failed to launch, and counts as the latter. A hold made by an
-- earlier call is never cleared by a later one.
function link.call(chat: string, key: string, status: string)
  local live = lives[chat]
  if not live then
    return
  end
  if status == "in_progress" or status == "completed" then
    live.calls[key] = true
  elseif status == "failed" then
    live.calls[key] = nil
  end
end

-- The chat's turn is over: its connection stays for the next one, for a while, or as long as the agent has work in the
-- background (which the chat says once).
function link.rest(chat: string)
  local live = lives[chat]
  if not live then
    return
  end
  if live.stale then
    link.drop(chat, link.CHANGED)
    return
  end
  live.fresh = false
  if live.idle then
    task.cancel(live.idle)
  end
  if next(live.calls) ~= nil then
    live.background = true
    live.calls = {}
  end
  if live.background then
    -- kept for as long as it takes: that work lives in the agent's process and ends with the connection
    if not live.told then
      live.told = true
      timeline.add(chat, "note", {
        text = "The agent started work in the background. This chat stays connected so the work can finish, until you stop it, close the chat or change the agent.",
      })
    end
    return
  end
  live.idle = task.delay(idleFor, function()
    if lives[chat] == live then
      link.drop(chat)
    end
  end)
end

-- The agent's own MCP servers as the session takes them, their headers and variables read from the keychain now; the
-- names of its HTTP ones, when the agent takes none over HTTP. Otherwise why they cannot be given.
local function serversOf(
  agent: roster.Agent,
  http: boolean
): ({ vnd_agent_client_protocol_McpServer }?, { string }, string?)
  local servers: { vnd_agent_client_protocol_McpServer } = {}
  local left: { string } = {}
  for _, server in agent.mcp do
    if server.type == "stdio" then
      local env, problem = roster.resolve(server.env or {})
      if not env then
        return nil, left, problem
      end
      table.insert(servers, {
        type = "stdio",
        name = server.name,
        command = server.command or "",
        args = server.args or {},
        env = env,
      })
    elseif http then
      local headers, problem = roster.resolve(server.headers or {})
      if not headers then
        return nil, left, problem
      end
      table.insert(servers, { type = "http", name = server.name, url = server.url or "", headers = headers })
    else
      table.insert(left, server.name)
    end
  end
  return servers, left, nil
end

-- The chat's connection, made when it has none, with its session: the chat's own loaded again when the agent can load
-- one, or a new one (and a note in the chat that the agent does not remember it). Otherwise the problem, in the
-- person's words, with what the agent wrote to its errors when it wrote something.
function link.attach(chat: string, agent: roster.Agent): (Live?, string?)
  local live = lives[chat]
  if live and not live.stale then
    if live.idle then
      task.cancel(live.idle)
      live.idle = nil
    end
    return live, nil
  end
  link.drop(chat)
  local opened, problem = transport.open(chat, agent)
  if not opened then
    return nil, problem
  end
  local cx = opened.cx
  local function quoted(said: string): string
    return transport.quoted(said, opened.errors())
  end
  -- kept at once, so that whatever ends it from here on (a stop, a failure) closes it and ends its lease
  local made: Live = {
    cx = cx,
    close = opened.close,
    agent = agent.id,
    stale = false,
    fresh = true,
    background = false,
    calls = {},
    told = false,
  }
  lives[chat] = made

  local capabilities = opened.agent.agent_capabilities
  local http = capabilities.mcp_capabilities.http
  local servers, left, unresolved = serversOf(agent, http)
  if not servers then
    link.drop(chat)
    return nil, unresolved
  end
  if http then
    local lease = app.tools.lease({ id = agent.id, name = agent.name }, { host = opened.host })
    made.lease = lease.token
    table.insert(servers, {
      type = "http",
      name = "vos",
      url = lease.url,
      headers = { { name = "Authorization", value = `Bearer {lease.token}` } },
    })
  end
  -- said once, when the session is new
  local unserved: string? = if #left > 0
    then `The agent does not take MCP servers over HTTP, so it was not given {table.concat(left, ", ")}.`
    else nil

  -- a session builder with the session's MCP servers
  local function with(builder: vnd_agent_client_protocol_SessionBuilder): vnd_agent_client_protocol_SessionBuilder
    for _, server in servers :: { vnd_agent_client_protocol_McpServer } do
      builder = builder:with_mcp_server(server)
    end
    return builder
  end

  local cwd = opened.cwd
  local row = db:one("select session from threads where id = :id", { id = chat })
  local before: string = if row then row.session else ""
  local afresh: string? = nil
  if before ~= "" and capabilities.load_session then
    local loaded, failed = with(cx:load_session(before, cwd)):start_session()
    if loaded then
      made.session = loaded
      return made, nil
    end
    -- the agent no longer has the session (it answers with an error): a new one; anything else ends here
    if not failed or failed.kind ~= "rpc" then
      link.drop(chat)
      return nil, quoted(link.sentence(failed))
    end
    tracing.warn("the agent could not load the chat's session", { error = failed.message, chat = chat })
    afresh =
      `The agent could not load this chat's session ({failed.message}), so it started a new one: it does not remember the earlier messages.`
  elseif before ~= "" then
    afresh =
      "The agent cannot load an earlier session, so it started a new one: it does not remember the earlier messages."
  end
  local started, failed = with(cx:build_session(cwd)):start_session()
  if not started then
    link.drop(chat)
    -- the agent's own refusal names the folder most often: one that is not there on its machine
    if failed and failed.kind == "rpc" then
      return nil, quoted(`The agent did not start a session in {cwd}: {failed.message}`)
    end
    return nil, quoted(link.sentence(failed))
  end
  made.session = started
  db:exec("update threads set session = :s where id = :id", { s = started.session_id, id = chat })
  if afresh then
    timeline.add(chat, "note", { text = afresh })
  end
  if unserved then
    timeline.add(chat, "note", { text = unserved })
  end
  return made, nil
end

return link
