--!strict
-- The host's members, as Teams uses them: who can be mentioned in a channel, the names a mention is written with for an
-- agent, and telling a person they were mentioned.
local mentions = require("./mentions")
local store = require("./store")
local text = require("lib:text")

local members = {}

export type Directory = { [string]: vos_app_Member }

-- The longest title and body of a notification, in characters (`app.notify` takes no more).
local TITLE_MAX = 200
local BODY_MAX = 2000

-- Every member by id, deactivated ones too: an id kept long ago still has a name.
function members.directory(): Directory
  local byId: Directory = {}
  for _, member in app.members.list() do
    byId[member.id] = member
  end
  return byId
end

-- The name of the member `id`, or nothing for an id that names nobody (another app, a member gone).
function members.nameOf(directory: Directory, id: string): string?
  local member = directory[id]
  return if member then member.name else nil
end

-- Whether `member` is one of the Agents app's agents, which a channel can have: those are the agents it asks.
function members.isAgentsAgent(member: vos_app_Member): boolean
  return member.kind == "agent" and member.provider == "agents"
end

-- Who can be mentioned in a channel by name: every active person, and the channel's own agents that are active.
function members.candidates(directory: Directory, channel: number): { mentions.Candidate }
  local list: { mentions.Candidate } = {}
  for _, member in directory do
    if member.kind == "user" and member.state == "active" then
      table.insert(list, { id = member.id, name = member.name })
    end
  end
  for _, agent in store.agents(channel) do
    local member = directory[agent]
    if member and member.state == "active" then
      table.insert(list, { id = member.id, name = member.name })
    end
  end
  return list
end

-- The text a message of `channel` keeps and the members it mentions: a person (whatever their state: a mention of
-- someone no longer active still names them), or one of the channel's agents. Anyone else is written by name.
function members.resolve(directory: Directory, channel: number, said: string): (string, { string })
  local agents: { [string]: boolean } = {}
  for _, agent in store.agents(channel) do
    agents[agent] = true
  end
  return mentions.resolve(said, members.candidates(directory, channel), function(id: string): boolean
    local member = directory[id]
    return member ~= nil and (member.kind == "user" or agents[id] == true)
  end, function(id: string): string?
    return members.nameOf(directory, id)
  end)
end

-- Tell each active person `ids` names that `author` mentioned them in `channel`: never the author, never an agent.
-- The body is the message, with names.
function members.tell(directory: Directory, channelName: string, author: string, said: string, ids: { string })
  local title =
    text.clip(`{members.nameOf(directory, author) or author} mentioned you in #{channelName}`, TITLE_MAX, "…")
  local body = text.clip(
    mentions.render(said, function(id: string): string?
      return members.nameOf(directory, id)
    end),
    BODY_MAX,
    "…"
  )
  for _, id in ids do
    local member = directory[id]
    if member and member.kind == "user" and member.state == "active" and id ~= author then
      app.notify { title = title, body = body, to = id }
    end
  end
end

-- A member id as an agent reads it: with the member's name, kind and state; `unknown` for an id that names nobody now.
function members.who(directory: Directory, id: string): teams_Who
  local member = directory[id]
  if not member then
    return { id = id, state = "unknown" }
  end
  return { id = id, name = member.name, kind = member.kind, state = member.state }
end

return members
