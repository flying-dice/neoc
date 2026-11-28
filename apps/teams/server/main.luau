--!strict
-- The Teams app's backend: channels where the people of this host and the Agents app's agents talk (store.luau).
-- Every member sees every channel. A person becomes one of a channel's people when they start it, post in it, are
-- added, or are mentioned; an agent is one of its agents when someone adds it. A message keeps each mention as a
-- reference, `<@memberId>`, and the ids it mentions (mentions.luau). A mention tells that person (`app.notify`), and a
-- person's message that mentions agents of the channel has each of them answer in it: a run (runs.luau), through the
-- Agents app (`ask_agent`). An agent's message never starts one: whether it is an answer or posted with a tool, its
-- mentions are shown and run nothing. An archived channel can be read; nothing is sent or run in it.
--
-- It serves on the RPC bus through the global `RPC`, typed by the generated `types/vos.d.luau`. The page's methods are
-- private (`_channels`, `_open`, `_send`, ...); what changes is told to the open windows as private notifications: a
-- new message (`_posted`), text an agent adds to its answer (`_piece`), anything else of a channel (`_changed`), and what
-- the agents answering in a channel are doing (`_activity`, kept in memory only). An agent can list the channels
-- (`list_channels`), read one (`read_channel`) and post in one (`send_message`).
local members = require("./members")
local mentions = require("./mentions")
local runs = require("./runs")
local store = require("./store")
local text = require("lib:text")

-- who made a call, as the member to keep: the person or the agent. Another app is no member: nothing is kept for it.
local function memberOf(ctx: vos_app_Context): string?
  return if ctx.actor.kind == "app" then nil else ctx.actor.id
end

-- the open windows read the channel again
local function changed(channel: number)
  RPC.send_notification("_changed", { channel = channel })
end

-- Post `said` in `channel` as `ctx`'s actor: the message, or why not. Its author, when a person, and each active person
-- it mentions become people of the channel; each person it mentions is told; and, when its author is a person, each
-- agent of the channel it mentions starts to answer it.
local function post(ctx: vos_app_Context, channel: store.ChannelRow, said: string): (teams_Message?, string?)
  if channel.archived then
    return nil, "This channel is archived."
  end
  local trimmed = text.trim(said)
  if trimmed == "" then
    return nil, "Write something first."
  end
  local directory = members.directory()
  local kept, ids = members.resolve(directory, channel.id, trimmed)
  local author = ctx.actor.id
  local by: store.AuthorKind = ctx.actor.kind
  local id = store.post(channel.id, { author = author, by = by, text = kept, mentions = ids })

  local joined = by == "user" and store.addPerson(channel.id, author)
  for _, mentioned in ids do
    local member = directory[mentioned]
    if member and member.kind == "user" and member.state == "active" then
      joined = store.addPerson(channel.id, mentioned) or joined
    end
  end
  local message = store.message(id) :: teams_Message
  RPC.send_notification("_posted", { channel = channel.id, message = message })
  if joined then
    changed(channel.id)
  end
  members.tell(directory, channel.name, author, kept, ids)

  -- only a person's message has agents answer: never an agent's, never an app's
  if by == "user" then
    for _, mentioned in ids do
      if store.hasAgent(channel.id, mentioned) then
        runs.start(channel.id, mentioned, id, author)
      end
    end
  end
  return message, nil
end

-- ---- the page ----------------------------------------------------------------------------------------------------

RPC.on_request("_channels", function(_params: {}, ctx: vos_app_Context): teams_ChannelsResult
  return { channels = store.channels(memberOf(ctx)) }
end)

RPC.on_request(
  "_create_channel",
  function(params: teams_CreateChannelParams, ctx: vos_app_Context): teams_CreateChannelResult
    local id, problem = store.create(params.name, memberOf(ctx))
    if not id then
      return ctx:fail(problem or "The channel could not be started.")
    end
    changed(id)
    return store.channel(id, memberOf(ctx)) :: teams_Channel
  end
)

RPC.on_request(
  "_rename_channel",
  function(params: teams_RenameChannelParams, ctx: vos_app_Context): teams_RenameChannelResult
    local problem = store.rename(params.channel, params.name)
    if problem then
      return ctx:fail(problem)
    end
    changed(params.channel)
    return store.channel(params.channel, memberOf(ctx)) :: teams_Channel
  end
)

RPC.on_request(
  "_archive_channel",
  function(params: teams_ArchiveChannelParams, ctx: vos_app_Context): teams_ArchiveChannelResult
    local problem = store.archive(params.channel, params.archived)
    if problem then
      return ctx:fail(problem)
    end
    if params.archived then
      -- nothing runs in an archived channel: its agents are stopped, and what they said stays
      runs.stopIn(params.channel)
    end
    changed(params.channel)
    return store.channel(params.channel, memberOf(ctx)) :: teams_Channel
  end
)

RPC.on_request("_open", function(params: teams_OpenParams, ctx: vos_app_Context): teams_OpenResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  local me = memberOf(ctx)
  if me then
    store.markRead(row.id, me)
  end
  local messages, more = store.messages(row.id)
  return { channel = store.channelFor(row, me), messages = messages, more = more, runs = runs.of(row.id) }
end)

RPC.on_request("_read", function(params: teams_ReadParams, ctx: vos_app_Context): teams_ReadResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  local me = memberOf(ctx)
  if me then
    store.markRead(row.id, me)
  end
  return store.channelFor(row, me)
end)

RPC.on_request("_send", function(params: teams_SendParams, ctx: vos_app_Context): teams_SendResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  local message, problem = post(ctx, row, params.text)
  if not message then
    return ctx:fail(problem or "The message could not be sent.")
  end
  return message
end)

RPC.on_request("_add_people", function(params: teams_AddPeopleParams, ctx: vos_app_Context): teams_AddPeopleResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  local directory = members.directory()
  for _, id in params.people do
    local member = directory[id]
    if not member or member.kind ~= "user" then
      return ctx:fail(`There is no person with the id {id}.`)
    elseif member.state ~= "active" then
      return ctx:fail(`{member.name} is no longer active.`)
    end
  end
  for _, id in params.people do
    store.addPerson(row.id, id)
  end
  changed(row.id)
  return store.channelFor(row, memberOf(ctx))
end)

RPC.on_request("_add_agent", function(params: teams_AddAgentParams, ctx: vos_app_Context): teams_AddAgentResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  local member = app.members.get(params.agent)
  if not member or not members.isAgentsAgent(member) then
    return ctx:fail("That is not one of the Agents app's agents.")
  elseif member.state ~= "active" then
    return ctx:fail(`{member.name} was removed from the Agents app.`)
  end
  store.addAgent(row.id, params.agent, memberOf(ctx))
  changed(row.id)
  return store.channelFor(row, memberOf(ctx))
end)

RPC.on_request("_remove_agent", function(params: teams_RemoveAgentParams, ctx: vos_app_Context): teams_RemoveAgentResult
  local row = store.channelRow(params.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  end
  runs.stopIn(row.id, params.agent)
  store.removeAgent(row.id, params.agent)
  changed(row.id)
  return store.channelFor(row, memberOf(ctx))
end)

RPC.on_request("_retry", function(params: teams_RetryParams, ctx: vos_app_Context): teams_RetryResult
  local run = store.run(params.run)
  local failure = if run and run.outcome == "failed" then store.failureOf(run.id) else nil
  if not run or not failure then
    return ctx:fail("There is nothing to try again.")
  end
  local row = store.channelRow(run.channel)
  if not row then
    return ctx:fail("There is no such channel.")
  elseif row.archived then
    return ctx:fail("This channel is archived.")
  elseif not store.hasAgent(row.id, run.agent) then
    return ctx:fail("That agent is no longer in this channel.")
  end
  -- the error row goes: the new run answers the same message, or leaves an error row of its own
  store.removeMessage(failure)
  local again = runs.start(row.id, run.agent, run.message, ctx.actor.id)
  changed(row.id)
  return { run = again }
end)

RPC.on_request("_stop", function(params: teams_StopParams, ctx: vos_app_Context): teams_StopResult
  local run = runs.live(params.run)
  if not run then
    return { stopped = false }
  end
  if run.started_by ~= ctx.actor.id then
    return ctx:fail("Only the person who started it can stop it.")
  end
  return { stopped = runs.stop(run.id) }
end)

-- ---- agents ------------------------------------------------------------------------------------------------------

RPC.on_request("list_channels", function(_params: {}, ctx: vos_app_Context): teams_ListChannelsResult
  local directory = members.directory()
  local channels: { teams_ChannelSummary } = {}
  for _, row in store.channelRows() do
    local people: { teams_Who } = {}
    for _, id in store.people(row.id) do
      table.insert(people, members.who(directory, id))
    end
    local agents: { teams_Who } = {}
    for _, id in store.agents(row.id) do
      table.insert(agents, members.who(directory, id))
    end
    table.insert(channels, { name = row.name, archived = row.archived, people = people, agents = agents })
  end
  return { you = memberOf(ctx), channels = channels }
end)

-- How many messages `read_channel` gives when it is not told.
local READ = 20

RPC.on_request("read_channel", function(params: teams_ReadChannelParams, ctx: vos_app_Context): teams_ReadChannelResult
  local row = store.channelNamed(params.channel)
  if not row then
    return ctx:fail(`There is no channel called #{params.channel}.`)
  end
  local directory = members.directory()
  local function nameOf(id: string): string?
    return members.nameOf(directory, id)
  end
  local found = store.messages(row.id, math.clamp(params.limit or READ, 1, 100), "text")
  local messages: { teams_ToolMessage } = {}
  for _, message in found do
    local mentioned: { teams_Who } = {}
    for _, id in message.mentions do
      table.insert(mentioned, members.who(directory, id))
    end
    table.insert(messages, {
      id = message.id,
      author = members.who(directory, message.author),
      text = mentions.render(message.text, nameOf),
      mentions = mentioned,
      at = message.created,
      state = message.state,
    })
  end
  return { channel = row.name, archived = row.archived, messages = messages }
end)

RPC.on_request("send_message", function(params: teams_SendMessageParams, ctx: vos_app_Context): teams_SendMessageResult
  local row = store.channelNamed(params.channel)
  if not row then
    return ctx:fail(`There is no channel called #{params.channel}.`)
  end
  local message, problem = post(ctx, row, params.text)
  if not message then
    return ctx:fail(problem or "The message could not be sent.")
  end
  return { channel = row.name, id = message.id }
end)

-- a run that was going when the backend last stopped did not finish
runs.recover()
