/**
 * A stand-in for the Teams app's backend, for stories and unit tests: the channels and their messages kept in the page,
 * with no host. It follows the backend's rules (server/store.luau, server/main.luau): a name is letters, digits and
 * dashes that no other channel has, whatever its capitals; posting makes its author and each active person it
 * mentions people of the channel; nothing is sent in an archived channel. A message that mentions an agent of the
 * channel has it answer, as a script of the agent's activity and text (`agentSays`), or fail when it says `fail`. It is
 * the host's directory of members too: the calls are made as `me`.
 */
type Channel = VosApp.Teams.Channel
type Message = VosApp.Teams.Message
type Run = VosApp.Teams.Run
import type { TeamsEventMap, TeamsEvents, TeamsMembers, TeamsRpc } from './teams.svelte'
import { nameProblem } from './names'

export interface FakeBackend {
  readonly rpc: TeamsRpc
  readonly events: TeamsEvents
  readonly members: TeamsMembers
  /** Send an event to the window, as the backend or the host does. */
  emit<N extends keyof TeamsEventMap>(name: N, data: TeamsEventMap[N]): void
  /** Post a message as someone else, as their window or an agent's tool does: the window hears it. */
  post(channel: number, author: string, text: string, by?: Message['by']): Message
}

export interface FakeOptions {
  /** The channels there are, without the counts: the fake counts what `me` has not read. */
  channels?: readonly Omit<Channel, 'unread' | 'mentions'>[]
  messages?: readonly Message[]
  /** The id of the last message each channel was read up to by `me`. */
  read?: Readonly<Record<number, number>>
  /** The runs going on, as the backend keeps them in memory. */
  runs?: readonly Run[]
  /** The host's members: the people first, then the agents. */
  members?: readonly VosMember[]
  /** The id of the member the calls are made as. */
  me?: string
  /** What an agent answers when it is mentioned, piece by piece (`Done.` when left out). */
  agentSays?: readonly string[]
  /** Milliseconds between two steps of an agent's answer. */
  step?: number
}

/** A failure the backend answers a call with (`ctx:fail`). */
class Refused extends Error {
  readonly code = -32010
}

const TOKEN = /<@([^<>\s]+)>/g

export function createFakeBackend(options: FakeOptions = {}): FakeBackend {
  const members = [...(options.members ?? [])]
  const me = options.me ?? members[0]?.id ?? 'me'
  const channels = (options.channels ?? []).map((c) => ({ ...c, people: [...c.people], agents: [...c.agents] }))
  const messages = [...(options.messages ?? [])]
  const read = new Map<number, number>(Object.entries(options.read ?? {}).map(([k, v]) => [Number(k), v]))
  const runs = [...(options.runs ?? [])]
  const step = options.step ?? 400
  const listeners = new Map<string, Set<(data: unknown) => void>>()
  let nextChannel = Math.max(0, ...channels.map((c) => c.id)) + 1
  let nextMessage = Math.max(0, ...messages.map((m) => m.id)) + 1
  let nextRun = Math.max(0, ...runs.map((r) => r.id)) + 1

  const emit = (name: string, data: unknown): void => listeners.get(name)?.forEach((fn) => fn(data))
  const later = <T>(answer: () => T): Promise<T> =>
    new Promise((resolve, reject) =>
      setTimeout(() => {
        try {
          resolve(answer())
        } catch (e) {
          reject(e)
        }
      }, 0)
    )
  const member = (id: string): VosMember | undefined => members.find((m) => m.id === id)
  const find = (id: number): (typeof channels)[number] => {
    const channel = channels.find((c) => c.id === id)
    if (!channel) throw new Refused('There is no such channel.')
    return channel
  }
  const shown = (channel: (typeof channels)[number]): Channel => {
    const unseen = messages.filter((m) => m.channel === channel.id && m.kind === 'text' && m.author !== me && m.id > (read.get(channel.id) ?? 0))
    return { ...channel, people: [...channel.people], agents: [...channel.agents], unread: unseen.length, mentions: unseen.filter((m) => m.mentions.includes(me)).length }
  }
  const sorted = (): Channel[] => [...channels].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' })).map(shown)
  const markRead = (channel: number): void => {
    const last = Math.max(0, ...messages.filter((m) => m.channel === channel).map((m) => m.id))
    read.set(channel, Math.max(read.get(channel) ?? 0, last))
  }
  const refusedName = (name: string, except?: number): string | null => {
    if (name === '') return 'A channel needs a name.'
    const problem = nameProblem(name)
    if (problem) return problem
    if (channels.some((c) => c.id !== except && c.name.toLocaleLowerCase() === name.toLocaleLowerCase())) return `Another channel is called #${name}.`
    return null
  }
  const now = (): string => new Date().toISOString()
  const add = (channel: number, draft: Omit<Message, 'id' | 'channel' | 'created'>): Message => {
    const message: Message = { id: nextMessage++, channel, created: now(), ...draft }
    messages.push(message)
    return message
  }
  const announce = (channel: number): void => emit('activity', { channel, runs: runs.filter((r) => r.channel === channel) })

  /** An agent answers, a step at a time: it reads, thinks, writes its answer piece by piece, and is done. */
  function answer(channel: number, agent: string, asked: Message, by: string): void {
    const run: Run = { id: nextRun++, channel, agent, started_by: by, message: asked.id, activity: 'reading' }
    runs.push(run)
    announce(channel)
    const failing = asked.text.includes('fail')
    const pieces = options.agentSays ?? ['Done.']
    const steps: (() => void)[] = [
      () => {
        run.activity = 'thinking'
        announce(channel)
      }
    ]
    if (failing) {
      steps.push(() => {
        runs.splice(runs.indexOf(run), 1)
        announce(channel)
        add(channel, { author: agent, by: 'agent', kind: 'failure', text: 'The agent could not be reached.', mentions: [], state: 'done', run: run.id })
        emit('changed', { channel })
      })
    } else {
      let said: Message | undefined
      for (const piece of pieces) {
        steps.push(() => {
          if (!runs.includes(run)) return
          if (run.activity !== 'writing') {
            run.activity = 'writing'
            announce(channel)
          }
          if (said) {
            said.text += piece
            emit('piece', { channel, message: said.id, text: piece })
          } else {
            said = add(channel, { author: agent, by: 'agent', kind: 'text', text: piece, mentions: [], state: 'writing', run: run.id })
            emit('posted', { channel, message: { ...said } })
          }
        })
      }
      steps.push(() => {
        if (!runs.includes(run)) return
        runs.splice(runs.indexOf(run), 1)
        announce(channel)
        if (said) said.state = 'done'
        emit('changed', { channel })
      })
    }
    steps.forEach((s, i) => setTimeout(s, step * (i + 1)))
  }

  /** Post as `author`: the message, its author and the active people it mentions in the channel, and the agents' runs. */
  function post(channel: number, author: string, text: string, by: Message['by'] = 'user'): Message {
    const found = find(channel)
    if (found.archived) throw new Refused('This channel is archived.')
    if (text.trim() === '') throw new Refused('Write something first.')
    let said = text.trim()
    // `@Name` of a person, or of an agent of the channel, is a mention too
    const named = members
      .filter((m) => (m.kind === 'user' && m.state === 'active') || found.agents.includes(m.id))
      .sort((a, b) => b.name.length - a.name.length)
    for (const m of named) said = said.split(`@${m.name}`).join(`<@${m.id}>`)
    const mentions = [...new Set([...said.matchAll(TOKEN)].map((t) => t[1] ?? ''))].filter(
      (id) => member(id)?.kind === 'user' || found.agents.includes(id)
    )
    const message = add(channel, { author, by, kind: 'text', text: said, mentions, state: 'done' })
    if (by === 'user' && !found.people.includes(author)) found.people.push(author)
    for (const id of mentions) if (member(id)?.kind === 'user' && member(id)?.state === 'active' && !found.people.includes(id)) found.people.push(id)
    emit('posted', { channel, message: { ...message } })
    if (by === 'user') for (const id of mentions) if (found.agents.includes(id)) answer(channel, id, message, author)
    return message
  }

  const rpc: TeamsRpc = {
    channels: () => later(() => ({ channels: sorted() })),
    create: ({ name }) =>
      later(() => {
        const problem = refusedName(name.trim())
        if (problem) throw new Refused(problem)
        const channel = { id: nextChannel++, name: name.trim(), archived: false, people: [me], agents: [], created: now(), created_by: me }
        channels.push(channel)
        return shown(channel)
      }),
    rename: ({ channel, name }) =>
      later(() => {
        const found = find(channel)
        const problem = refusedName(name.trim(), channel)
        if (problem) throw new Refused(problem)
        found.name = name.trim()
        return shown(found)
      }),
    archive: ({ channel, archived }) =>
      later(() => {
        const found = find(channel)
        found.archived = archived
        if (archived) {
          for (const run of runs.filter((r) => r.channel === channel)) runs.splice(runs.indexOf(run), 1)
          announce(channel)
        }
        return shown(found)
      }),
    open: ({ channel }) =>
      later(() => {
        const found = find(channel)
        markRead(channel)
        return { channel: shown(found), messages: messages.filter((m) => m.channel === channel).map((m) => ({ ...m })), more: false, runs: runs.filter((r) => r.channel === channel) }
      }),
    read: ({ channel }) =>
      later(() => {
        markRead(channel)
        return shown(find(channel))
      }),
    send: ({ channel, text }) => later(() => post(channel, me, text)),
    addPeople: ({ channel, people }) =>
      later(() => {
        const found = find(channel)
        for (const id of people) if (!found.people.includes(id)) found.people.push(id)
        return shown(found)
      }),
    addAgent: ({ channel, agent }) =>
      later(() => {
        const found = find(channel)
        if (member(agent)?.provider !== 'agents') throw new Refused("That is not one of the Agents app's agents.")
        if (!found.agents.includes(agent)) found.agents.push(agent)
        return shown(found)
      }),
    removeAgent: ({ channel, agent }) =>
      later(() => {
        const found = find(channel)
        found.agents = found.agents.filter((a) => a !== agent)
        return shown(found)
      }),
    retry: ({ run }) =>
      later(() => {
        const failure = messages.find((m) => m.run === run && m.kind === 'failure')
        if (!failure) throw new Refused('There is nothing to try again.')
        messages.splice(messages.indexOf(failure), 1)
        const asked = messages.find((m) => m.channel === failure.channel && m.kind === 'text' && m.mentions.includes(failure.author)) ?? failure
        answer(failure.channel, failure.author, { ...asked, text: asked.text.replace('fail', '') }, me)
        emit('changed', { channel: failure.channel })
        return { run: nextRun - 1 }
      }),
    stop: ({ run }) =>
      later(() => {
        const found = runs.find((r) => r.id === run)
        if (!found) return { stopped: false }
        if (found.started_by !== me) throw new Refused('Only the person who started it can stop it.')
        runs.splice(runs.indexOf(found), 1)
        const said = messages.find((m) => m.run === run && m.kind === 'text')
        if (said) said.state = 'stopped'
        announce(found.channel)
        emit('changed', { channel: found.channel })
        return { stopped: true }
      })
  }

  const events: TeamsEvents = {
    on: (name, fn) => {
      const set = listeners.get(name) ?? new Set()
      listeners.set(name, set)
      const listener = fn as (data: unknown) => void
      set.add(listener)
      return () => set.delete(listener)
    }
  }

  const directory: TeamsMembers = {
    me: () => later(() => member(me) ?? { id: me, kind: 'user', name: 'You', role: '', state: 'active', owner: true, createdAt: 0 }),
    list: () => later(() => [...members]),
    onChange: () => () => {}
  }

  return { rpc, events, members: directory, emit: (name, data) => emit(name, data), post }
}

/** A backend that cannot be reached: every call fails as the host says when an app does not answer. */
export function createFailingBackend(message = 'The Teams app is not running.'): FakeBackend {
  const fail = (): Promise<never> => Promise.reject(new Error(message))
  const backend = createFakeBackend()
  const rpc = Object.fromEntries(Object.keys(backend.rpc).map((key) => [key, fail])) as unknown as TeamsRpc
  return { ...backend, rpc }
}
