--!strict
-- The channels, who is in each, their messages, the agents' runs and what each person has read, in the app's own
-- database. Everything that changes them is here, and says why when it cannot: a function that changes something
-- answers with a plain sentence when it refused (the handler and the tool pass it on as it is), and with nothing when
-- it did what it was asked.
--
-- Members are kept by id, never by name: a channel's people and agents, a message's author and the members it mentions
-- (`mentions`, a JSON list), a run's agent and who started it, and a person's place in each channel (`reads`).
local codec = require("./codec")
local text = require("lib:text")
local unicode = require("lib:unicode")
local db = app.db

local store = {}

local NOW = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')"
-- The longest name a channel has, in characters.
local NAME_MAX = 80
-- How many of a channel's messages it opens with: the latest.
local OPEN = 200

db:migrate {
  [1] = [[
    create table channels (
      id integer primary key,
      name text not null,
      key text not null unique,
      created_by text,
      created text not null,
      archived integer not null default 0
    );
    create table channel_people (
      channel_id integer not null,
      member text not null,
      since text not null,
      primary key (channel_id, member)
    );
    create table channel_agents (
      channel_id integer not null,
      agent text not null,
      chat text,
      added_by text,
      since text not null,
      primary key (channel_id, agent)
    );
    create table messages (
      id integer primary key,
      channel_id integer not null,
      author text not null,
      author_kind text not null,
      kind text not null default 'text',
      text text not null default '',
      mentions text not null default '[]',
      state text not null default 'done',
      run_id integer,
      created text not null
    );
    create index messages_by_channel on messages(channel_id, id);
    create table runs (
      id integer primary key,
      channel_id integer not null,
      agent text not null,
      message_id integer not null,
      started_by text not null,
      chat text,
      answer_id integer,
      outcome text,
      error text,
      created text not null
    );
    create index runs_by_agent on runs(channel_id, agent, id);
    create table reads (
      channel_id integer not null,
      member text not null,
      message_id integer not null,
      primary key (channel_id, member)
    );
  ]],
}

export type ChannelRow = { id: number, name: string, archived: boolean, created: string, created_by: string? }

local function channelRowOf(row: { [string]: any }): ChannelRow
  return {
    id = row.id,
    name = row.name,
    archived = row.archived == 1,
    created = row.created,
    created_by = row.created_by,
  }
end

local CHANNEL = "select id, name, archived, created, created_by from channels"

-- The key a name is unique under: the name with its capitals folded, so `Design` and `design` are one name.
local function keyOf(name: string): string
  return unicode.fold(name)
end

-- Why `name` is not a channel's name, or nothing when it is: letters, digits and dashes, 1 to 80 characters.
function store.nameProblem(name: string): string?
  local count = 0
  for _, code in utf8.codes(name) do
    count += 1
    local char = utf8.char(code)
    if char ~= "-" and not unicode.is_alphabetic(char) and not unicode.is_numeric(char) then
      return "A channel's name is letters, digits and dashes, with no spaces."
    end
  end
  if count == 0 then
    return "A channel needs a name."
  elseif count > NAME_MAX then
    return `A channel's name is at most {NAME_MAX} characters.`
  end
  return nil
end

-- Why `name` cannot be the name of a channel (`except` is the channel being renamed), or nothing when it can.
local function refused(name: string, except: number?): string?
  local problem = store.nameProblem(name)
  if problem then
    return problem
  end
  local other = db:one("select id from channels where key = :k and id <> :id", { k = keyOf(name), id = except or 0 })
  return if other then `Another channel is called #{name}.` else nil
end

function store.channelRow(id: number): ChannelRow?
  local row = db:one(`{CHANNEL} where id = :id`, { id = id })
  return if row then channelRowOf(row) else nil
end

-- The channel called `name` (a `#` before it is fine), whatever its capitals: how an agent names a channel.
function store.channelNamed(name: string): ChannelRow?
  local wanted = text.trim(name)
  if string.sub(wanted, 1, 1) == "#" then
    wanted = string.sub(wanted, 2)
  end
  local row = db:one(`{CHANNEL} where key = :k`, { k = keyOf(wanted) })
  return if row then channelRowOf(row) else nil
end

-- Every channel by name.
function store.channelRows(): { ChannelRow }
  local rows: { ChannelRow } = {}
  for _, row in db:all(`{CHANNEL} order by key, id`) do
    table.insert(rows, channelRowOf(row))
  end
  return rows
end

-- The member ids of a channel's people, in the order they joined.
function store.people(channel: number): { string }
  local ids: { string } = {}
  for _, row in db:all("select member from channel_people where channel_id = :c order by rowid", { c = channel }) do
    table.insert(ids, row.member)
  end
  return ids
end

-- The member ids of a channel's agents, in the order they were added.
function store.agents(channel: number): { string }
  local ids: { string } = {}
  for _, row in db:all("select agent from channel_agents where channel_id = :c order by rowid", { c = channel }) do
    table.insert(ids, row.agent)
  end
  return ids
end

function store.hasAgent(channel: number, agent: string): boolean
  return db:one(
    "select 1 as found from channel_agents where channel_id = :c and agent = :a",
    { c = channel, a = agent }
  ) ~= nil
end

-- How many messages others posted in a channel that `me` has not read, and how many of those mention them. Nobody
-- (another app) has read nothing and is mentioned by nothing.
local function unread(channel: number, me: string?): (number, number)
  if not me then
    return 0, 0
  end
  local row = db:one(
    [[select count(*) as unread, coalesce(sum(instr(m.mentions, :needle) > 0), 0) as mentions
      from messages m
      where m.channel_id = :c and m.kind = 'text' and m.author <> :me
        and m.id > coalesce((select message_id from reads where channel_id = :c and member = :me), 0)]],
    { c = channel, me = me, needle = `"{me}"` }
  )
  if not row then
    return 0, 0
  end
  return row.unread, row.mentions
end

-- A channel as `me` sees it: who is in it, and what they have not read of it.
function store.channelFor(row: ChannelRow, me: string?): teams_Channel
  local count, mentions = unread(row.id, me)
  return {
    id = row.id,
    name = row.name,
    archived = row.archived,
    people = store.people(row.id),
    agents = store.agents(row.id),
    unread = count,
    mentions = mentions,
    created = row.created,
    created_by = row.created_by,
  }
end

function store.channel(id: number, me: string?): teams_Channel?
  local row = store.channelRow(id)
  return if row then store.channelFor(row, me) else nil
end

function store.channels(me: string?): { teams_Channel }
  local channels: { teams_Channel } = {}
  for _, row in store.channelRows() do
    table.insert(channels, store.channelFor(row, me))
  end
  return channels
end

-- Start a channel called `name`: answers with its id, or with nothing and why not. `by`, who started it, is one of
-- its people; nil for nobody (another app).
function store.create(name: string, by: string?): (number?, string?)
  local named = text.trim(name)
  local problem = refused(named)
  if problem then
    return nil, problem
  end
  local id: number = 0
  db:tx(function()
    local made = db:exec(
      `insert into channels(name, key, created_by, created) values (:n, :k, nullif(:by, ''), {NOW})`,
      { n = named, k = keyOf(named), by = by or "" }
    )
    id = made.last_insert_id
    if by then
      db:exec(`insert into channel_people(channel_id, member, since) values (:c, :m, {NOW})`, { c = id, m = by })
    end
    return nil
  end)
  return id, nil
end

function store.rename(id: number, name: string): string?
  if not store.channelRow(id) then
    return "There is no such channel."
  end
  local named = text.trim(name)
  local problem = refused(named, id)
  if problem then
    return problem
  end
  db:exec("update channels set name = :n, key = :k where id = :id", { id = id, n = named, k = keyOf(named) })
  return nil
end

function store.archive(id: number, archived: boolean): string?
  local changed =
    db:exec("update channels set archived = :a where id = :id", { id = id, a = if archived then 1 else 0 })
  return if changed.changes == 0 then "There is no such channel." else nil
end

-- Make `member` one of a channel's people: answers whether they were not one before.
function store.addPerson(channel: number, member: string): boolean
  local made = db:exec(
    `insert or ignore into channel_people(channel_id, member, since) values (:c, :m, {NOW})`,
    { c = channel, m = member }
  )
  return made.changes > 0
end

function store.addAgent(channel: number, agent: string, by: string?): boolean
  local made = db:exec(
    `insert or ignore into channel_agents(channel_id, agent, added_by, since) values (:c, :a, nullif(:by, ''), {NOW})`,
    { c = channel, a = agent, by = by or "" }
  )
  return made.changes > 0
end

function store.removeAgent(channel: number, agent: string)
  db:exec("delete from channel_agents where channel_id = :c and agent = :a", { c = channel, a = agent })
end

-- The Agents chat the channel keeps with `agent`, which each of its runs goes on in; nil before its first.
function store.chatOf(channel: number, agent: string): string?
  local row = db:one("select chat from channel_agents where channel_id = :c and agent = :a", { c = channel, a = agent })
  return if row then row.chat else nil
end

function store.keepChat(channel: number, agent: string, chat: string?)
  db:exec(
    "update channel_agents set chat = nullif(:chat, '') where channel_id = :c and agent = :a",
    { c = channel, a = agent, chat = chat or "" }
  )
end

-- ---- messages ----------------------------------------------------------------------------------------------------

export type Kind = "text" | "failure"
export type State = "done" | "writing" | "stopped" | "failed"
export type AuthorKind = "user" | "agent" | "app"

-- A message to post: who said it, what it is, and the member ids it mentions.
export type Draft = {
  author: string,
  by: AuthorKind,
  kind: Kind?,
  text: string,
  mentions: { string }?,
  state: State?,
  run: number?,
}

local MESSAGE = "select id, channel_id, author, author_kind, kind, text, mentions, state, run_id, created from messages"

local function messageOf(row: { [string]: any }): teams_Message
  return {
    id = row.id,
    channel = row.channel_id,
    author = row.author,
    by = row.author_kind,
    kind = row.kind,
    text = row.text,
    mentions = codec.strings(row.mentions),
    state = row.state,
    run = row.run_id,
    created = row.created,
  }
end

function store.post(channel: number, draft: Draft): number
  local made = db:exec(
    "insert into messages(channel_id, author, author_kind, kind, text, mentions, state, run_id, created) "
      .. `values (:c, :a, :by, :k, :t, :m, :s, nullif(:r, 0), {NOW})`,
    {
      c = channel,
      a = draft.author,
      by = draft.by,
      k = draft.kind or "text",
      t = draft.text,
      m = codec.list(draft.mentions or {}),
      s = draft.state or "done",
      r = draft.run or 0,
    }
  )
  return made.last_insert_id
end

function store.message(id: number): teams_Message?
  local row = db:one(`{MESSAGE} where id = :id`, { id = id })
  return if row then messageOf(row) else nil
end

-- A channel's latest messages, oldest first, and whether there are older ones. `kind` keeps only messages of that
-- kind; `limit` is how many (the most a channel opens with when left out).
function store.messages(channel: number, limit: number?, kind: Kind?): ({ teams_Message }, boolean)
  local most = limit or OPEN
  local rows = db:all(
    `{MESSAGE} where channel_id = :c and (:k = '' or kind = :k) order by id desc limit :n`,
    { c = channel, k = kind or "", n = most + 1 }
  )
  local messages: { teams_Message } = {}
  for i = math.min(#rows, most), 1, -1 do
    table.insert(messages, messageOf(rows[i]))
  end
  return messages, #rows > most
end

-- The text messages of a channel after `after` and before `before`, oldest first, the latest `limit` of them; none
-- by `except` (an agent, who knows what it said).
function store.between(channel: number, after: number, before: number, limit: number, except: string): { teams_Message }
  local rows = db:all(
    `{MESSAGE} where channel_id = :c and kind = 'text' and id > :after and id < :before and author <> :except `
      .. "order by id desc limit :n",
    { c = channel, after = after, before = before, except = except, n = limit }
  )
  local messages: { teams_Message } = {}
  for i = #rows, 1, -1 do
    table.insert(messages, messageOf(rows[i]))
  end
  return messages
end

-- Text an agent added to the answer it is writing.
function store.append(id: number, piece: string)
  db:exec("update messages set text = text || :p where id = :id", { id = id, p = piece })
end

-- An answer as it ended: its whole text, the members it mentions, and how it ended.
function store.settle(id: number, said: string, mentions: { string }, state: State)
  db:exec(
    "update messages set text = :t, mentions = :m, state = :s where id = :id",
    { id = id, t = said, m = codec.list(mentions), s = state }
  )
end

function store.removeMessage(id: number)
  db:exec("delete from messages where id = :id", { id = id })
end

-- `member` has read the channel up to its latest message.
function store.markRead(channel: number, member: string)
  local last = db:one("select coalesce(max(id), 0) as id from messages where channel_id = :c", { c = channel })
  db:exec(
    [[insert into reads(channel_id, member, message_id) values (:c, :m, :id)
      on conflict(channel_id, member) do update set message_id = max(message_id, excluded.message_id)]],
    { c = channel, m = member, id = if last then last.id else 0 }
  )
end

-- ---- runs --------------------------------------------------------------------------------------------------------

export type RunRow = {
  id: number,
  channel: number,
  agent: string,
  message: number,
  started_by: string,
  chat: string?,
  answer: number?,
  outcome: string?,
  error: string?,
}

local RUN = "select id, channel_id, agent, message_id, started_by, chat, answer_id, outcome, error from runs"

local function runOf(row: { [string]: any }): RunRow
  return {
    id = row.id,
    channel = row.channel_id,
    agent = row.agent,
    message = row.message_id,
    started_by = row.started_by,
    chat = row.chat,
    answer = row.answer_id,
    outcome = row.outcome,
    error = row.error,
  }
end

function store.addRun(channel: number, agent: string, message: number, by: string): number
  local made = db:exec(
    `insert into runs(channel_id, agent, message_id, started_by, created) values (:c, :a, :m, :by, {NOW})`,
    { c = channel, a = agent, m = message, by = by }
  )
  return made.last_insert_id
end

function store.run(id: number): RunRow?
  local row = db:one(`{RUN} where id = :id`, { id = id })
  return if row then runOf(row) else nil
end

function store.runChat(id: number, chat: string)
  db:exec("update runs set chat = :chat where id = :id", { id = id, chat = chat })
end

function store.runAnswer(id: number, message: number)
  db:exec("update runs set answer_id = :m where id = :id", { id = id, m = message })
end

function store.endRun(id: number, outcome: string, problem: string?)
  db:exec(
    "update runs set outcome = :o, error = nullif(:e, '') where id = :id",
    { id = id, o = outcome, e = problem or "" }
  )
end

-- The message the agent's last run in the channel that reached it answered, before `before`: what it has been told so
-- far. 0 before its first.
function store.answeredUpTo(channel: number, agent: string, before: number): number
  local row = db:one(
    [[select coalesce(max(message_id), 0) as id from runs
      where channel_id = :c and agent = :a and outcome in ('complete', 'stopped') and message_id < :b]],
    { c = channel, a = agent, b = before }
  )
  return if row then row.id else 0
end

-- The error row of a run, if it has one.
function store.failureOf(run: number): number?
  local row = db:one("select id from messages where run_id = :r and kind = 'failure'", { r = run })
  return if row then row.id else nil
end

-- The runs that were going when the backend last stopped: none outlives it.
function store.unfinished(): { RunRow }
  local rows: { RunRow } = {}
  for _, row in db:all(`{RUN} where outcome is null order by id`) do
    table.insert(rows, runOf(row))
  end
  return rows
end

return store
