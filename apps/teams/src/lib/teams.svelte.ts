type Channel = VosApp.Teams.Channel
type Message = VosApp.Teams.Message
type Run = VosApp.Teams.Run
import { described, whoIs, whoOf, type Who } from '@vos/kit/members'
import { isAgentsAgent } from './members'
import { referenced } from './mentions'
import { nameProblem } from './names'
import { rows, type Row } from './timeline'

/**
 * What the window needs of the backend: the channels, one channel's messages, and each way of changing them (the app's
 * private methods on the bus, `_channels` ...: `App.svelte` sends them).
 */
export interface TeamsRpc {
  channels(): Promise<VosApp.Teams.ChannelList>
  create(params: VosApp.Teams.CreateChannelParams): Promise<Channel>
  rename(params: VosApp.Teams.RenameChannelParams): Promise<Channel>
  archive(params: VosApp.Teams.ArchiveChannelParams): Promise<Channel>
  open(params: VosApp.Teams.OpenParams): Promise<VosApp.Teams.ChannelView>
  read(params: VosApp.Teams.ReadParams): Promise<Channel>
  send(params: VosApp.Teams.SendParams): Promise<Message>
  addPeople(params: VosApp.Teams.AddPeopleParams): Promise<Channel>
  addAgent(params: VosApp.Teams.AddAgentParams): Promise<Channel>
  removeAgent(params: VosApp.Teams.RemoveAgentParams): Promise<Channel>
  retry(params: VosApp.Teams.RetryParams): Promise<VosApp.Teams.RetryResult>
  stop(params: VosApp.Teams.StopParams): Promise<VosApp.Teams.StopResult>
}

/** What the window hears: the backend's private notifications, and the host's `host:reconnected`. */
export interface TeamsEventMap {
  posted: VosApp.Teams.PostedParams
  piece: VosApp.Teams.PieceParams
  changed: VosApp.Teams.ChangedParams
  activity: VosApp.Teams.ActivityParams
  'host:reconnected': unknown
}
export interface TeamsEvents {
  on<N extends keyof TeamsEventMap>(name: N, fn: (data: TeamsEventMap[N]) => void): () => void
}
/** The people and agents of the host, who Teams names by id (`vos.members`: `App.svelte` reads it). */
export interface TeamsMembers {
  /** The person signed in: who the window is for. */
  me(): Promise<VosMember>
  /** Every member, deactivated ones too: the people first, then the agents. */
  list(): Promise<readonly VosMember[]>
  /** Hear that a member was added or changed; returns a function that stops listening. */
  onChange(fn: () => void): () => void
  /** Record a read that failed (`vos.tracing.warn`): `vos.members` is not a bus call, so nothing else records it. */
  warn?(message: string, fields: { readonly [key: string]: unknown }): void
}

/** Who can be mentioned in the open channel, in the order the list shows them. */
export interface Mentionable {
  people: Who[]
  agents: Who[]
  /** The active people who are not in the channel: a mention adds them. */
  others: Who[]
}

/**
 * A view in front of the open channel, in its column (the kit has no sheet yet, so a sheet's task takes the detail
 * column, as the other apps' do): starting a channel, renaming the open one, or its details.
 */
export type Sheet = 'new' | 'rename' | 'details'

const messageOf = (e: unknown): string => (e instanceof Error ? e.message : String(e))
/** The backend refused what it was sent (`ctx:fail`), as opposed to not being reached. */
const isRefusal = (e: unknown): boolean => (e as { code?: unknown } | null)?.code === -32010

/**
 * One window's Teams. The channels and their messages are the backend's: this holds the last of each it answered with,
 * and keeps the open channel up to date as the backend tells of new messages, of an agent's answer as it is written and
 * of what each agent is doing. What is the window's own is here: which channel is open, what is typed, and which sheet
 * is up.
 */
export class Teams {
  #channels = $state.raw<readonly Channel[]>([])
  #loaded = $state(false)
  #members = $state.raw<readonly VosMember[] | null>(null)
  #byId = $derived(new Map((this.#members ?? []).map((m) => [m.id, m])))
  #me = $state.raw<VosMember | null>(null)
  #open = $state<number | null>(null)
  #messages = $state.raw<readonly Message[]>([])
  #runs = $state.raw<readonly Run[]>([])
  #more = $state(false)
  // why the last call failed: the backend's own message, or the host's. It stays until a call works
  #failure = $state<string | null>(null)
  // a window too narrow for both shows the channels until one is picked
  #browsing = $state(true)
  #sheet = $state<Sheet | null>(null)
  // what the backend refused of the name that was sent (it is taken): it goes when the name is typed in again
  #refused = $state<string | null>(null)
  #busy = $state(false)
  // the drafts of the channels left with something typed, by channel
  readonly #drafts = new Map<number, string>()
  /** What is typed in the open channel's composer. */
  draft = $state('')
  /** Who was picked from the mention list for the draft: each `@Name` of theirs is sent as a mention. */
  picked = $state.raw<readonly Who[]>([])
  /** The name typed in the sheet that starts or renames a channel. */
  name = $state('')
  /** The archived channels are shown in the sidebar. */
  showArchived = $state(false)
  /** The details sheet is showing who can be added: people or agents. */
  adding = $state<'people' | 'agents' | null>(null)
  /** The clock the day lines are read against; a story or a test sets it. */
  now = $state(new Date())

  readonly #rpc: TeamsRpc
  readonly #events: TeamsEvents
  readonly #directory: TeamsMembers

  constructor(rpc: TeamsRpc, events: TeamsEvents, directory: TeamsMembers) {
    this.#rpc = rpc
    this.#events = events
    this.#directory = directory
  }

  /** Whether the channels have been read once: until then there is nothing to say about them. */
  get loaded(): boolean {
    return this.#loaded
  }
  get failure(): string | null {
    return this.#failure
  }
  /** The channels are in front, not one of them (it matters only in a window too narrow for both). */
  get browsing(): boolean {
    return this.#browsing
  }
  get sheet(): Sheet | null {
    return this.#sheet
  }
  get refused(): string | null {
    return this.#refused
  }
  get busy(): boolean {
    return this.#busy
  }
  /** The id of the person signed in; undefined until it has been read. */
  get me(): string | undefined {
    return this.#me?.id
  }
  /** The open channel's messages, oldest first. */
  get messages(): readonly Message[] {
    return this.#messages
  }
  /** The agents answering in the open channel now, with what each is doing. */
  get runs(): readonly Run[] {
    return this.#runs
  }
  /** The open channel has older messages than these. */
  get more(): boolean {
    return this.#more
  }

  /** The channels that are not archived, by name. */
  readonly active: Channel[] = $derived(this.#channels.filter((c) => !c.archived))
  readonly archived: Channel[] = $derived(this.#channels.filter((c) => c.archived))
  /** The open channel. */
  readonly channel: Channel | undefined = $derived(this.#channels.find((c) => c.id === this.#open))
  /** The open channel's rows: a line for each day, messages under their headers, error rows. */
  readonly rows: Row[] = $derived(rows(this.#messages, this.now))
  /** What is wrong with the name typed in the sheet. */
  readonly nameProblem: string | null = $derived(nameProblem(this.name))

  /** The member `id` names, as they are now. Until the members have been read, nobody is called unknown. */
  who(id: string): Who {
    if (this.#members === null) return { id, name: '', avatar: '', agent: id.includes(':'), state: 'active' }
    return whoIs(this.#byId, id)
  }

  /** The name of the member `id` names, for a mention and a heading. */
  nameOf(id: string): string {
    return this.who(id).name
  }

  /** How a member is said aloud: their name, and what they are when it is not plain. */
  said(id: string): string {
    return described(this.who(id))
  }

  /** The open channel's people and agents, as they are now. */
  readonly people: Who[] = $derived((this.channel?.people ?? []).map((id) => this.who(id)))
  readonly agents: Who[] = $derived((this.channel?.agents ?? []).map((id) => this.who(id)))

  /** Who can be mentioned in the open channel: its people, then its agents, then the other people. Never yourself. */
  readonly mentionable: Mentionable = $derived.by(() => {
    const channel = this.channel
    const me = this.#me?.id
    if (!channel) return { people: [], agents: [], others: [] }
    const active = (who: Who): boolean => who.state === 'active' && who.id !== me
    const inChannel = new Set(channel.people)
    return {
      people: this.people.filter(active),
      agents: this.agents.filter((who) => who.state === 'active'),
      others: (this.#members ?? []).filter((m) => m.kind === 'user' && !inChannel.has(m.id)).map(whoOf).filter(active)
    }
  })

  /** The people who can be added to the open channel: active, and not in it. */
  readonly addablePeople: Who[] = $derived.by(() => {
    const inChannel = new Set(this.channel?.people ?? [])
    return (this.#members ?? []).filter((m) => m.kind === 'user' && m.state === 'active' && !inChannel.has(m.id)).map(whoOf)
  })

  /** The agents that can be added to the open channel: the Agents app's, active, and not in it. */
  readonly addableAgents: Who[] = $derived.by(() => {
    const inChannel = new Set(this.channel?.agents ?? [])
    return (this.#members ?? []).filter((m) => isAgentsAgent(m) && m.state === 'active' && !inChannel.has(m.id)).map(whoOf)
  })

  /** Whether the person signed in may stop a run: only who started it may. */
  canStop(run: Run): boolean {
    return this.#me !== null && run.started_by === this.#me.id
  }

  /** Take a channel as the backend has it now, in its place in the list. */
  #keep(channel: Channel): void {
    const others = this.#channels.filter((c) => c.id !== channel.id)
    this.#channels = [...others, channel].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }) || a.id - b.id)
  }

  /** Run a call; a failure is kept, to be shown. Answers whether it worked. */
  async #run<T>(call: Promise<T>, then: (value: T) => void, refused?: (message: string) => void): Promise<boolean> {
    try {
      then(await call)
      this.#failure = null
      return true
    } catch (e) {
      if (refused && isRefusal(e)) refused(messageOf(e))
      else this.#failure = messageOf(e)
      return false
    }
  }

  async #readChannels(): Promise<void> {
    await this.#run(this.#rpc.channels(), ({ channels }) => {
      this.#channels = channels
      this.#loaded = true
      if (this.#open !== null && !channels.some((c) => c.id === this.#open)) this.#close()
    })
  }

  /** Read the members: the window then shows each one as they are now. The backend's failure, if any, stays. */
  async #readMembers(): Promise<void> {
    try {
      const [members, me] = await Promise.all([this.#directory.list(), this.#directory.me()])
      this.#members = members
      this.#me = me
    } catch (e) {
      this.#failure = messageOf(e)
      this.#directory.warn?.('the members could not be read', { error: String(e) })
    }
  }

  /** Read the open channel again: its messages, who is in it, and what its agents are doing. It is read. */
  async #reopen(): Promise<void> {
    const id = this.#open
    if (id === null) return
    try {
      const view = await this.#rpc.open({ channel: id })
      if (this.#open !== id) return
      this.#keep(view.channel)
      this.#messages = view.messages
      this.#runs = view.runs
      this.#more = view.more
      this.#failure = null
    } catch (e) {
      if (this.#open === id) this.#failure = messageOf(e)
    }
  }

  #close(): void {
    this.#open = null
    this.#messages = []
    this.#runs = []
    this.#more = false
    this.#browsing = true
  }

  /** Read the channels, the members and the open channel. */
  async load(): Promise<void> {
    await this.#readChannels()
    await this.#readMembers()
    await this.#reopen()
  }

  /** A message was posted: shown at once in the open channel (and read), counted in another. */
  #posted(params: VosApp.Teams.PostedParams): void {
    if (params.channel !== this.#open) {
      void this.#readChannels()
      return
    }
    const message = params.message
    if (!this.#messages.some((m) => m.id === message.id)) {
      this.#messages = [...this.#messages, message].sort((a, b) => a.id - b.id)
    }
    void this.#run(this.#rpc.read({ channel: params.channel }), (channel) => this.#keep(channel))
  }

  /** Text an agent added to the answer it is writing in the open channel. */
  #piece(params: VosApp.Teams.PieceParams): void {
    if (params.channel !== this.#open) return
    this.#messages = this.#messages.map((m) => (m.id === params.message ? { ...m, text: m.text + params.text } : m))
  }

  #changed(params: VosApp.Teams.ChangedParams): void {
    void this.#readChannels()
    if (params.channel === this.#open) void this.#reopen()
  }

  #activity(params: VosApp.Teams.ActivityParams): void {
    if (params.channel === this.#open) this.#runs = params.runs
  }

  /**
   * Hear the backend while the window is open: new messages, an agent's answer as it is written, what the agents are
   * doing and anything else of a channel; the host connection coming back (what happened while it was away reached
   * nobody); and a member added or changed. Returns a function that stops listening.
   */
  listen(): () => void {
    const stops = [
      this.#events.on('posted', (p) => this.#posted(p)),
      this.#events.on('piece', (p) => this.#piece(p)),
      this.#events.on('changed', (p) => this.#changed(p)),
      this.#events.on('activity', (p) => this.#activity(p)),
      this.#events.on('host:reconnected', () => void this.load()),
      this.#directory.onChange(() => void this.#readMembers())
    ]
    return () => stops.forEach((stop) => stop())
  }

  /** Open a channel: its messages, read. What was typed in the one left is kept for it. */
  async select(channel: Channel): Promise<void> {
    if (this.#open !== null) this.#drafts.set(this.#open, this.draft)
    this.#open = channel.id
    this.#browsing = false
    this.#messages = []
    this.#runs = []
    this.draft = this.#drafts.get(channel.id) ?? ''
    this.picked = []
    await this.#reopen()
  }

  /** Leave the channel for the channels (a narrow window shows one or the other). */
  back(): void {
    this.#browsing = true
  }

  /** Send what is typed in the open channel. What was typed comes back when it could not be sent. */
  async send(): Promise<void> {
    const channel = this.channel
    const typed = this.draft
    if (!channel || typed.trim() === '' || channel.archived) return
    const picked = this.picked
    this.draft = ''
    this.picked = []
    const sent = await this.#run(this.#rpc.send({ channel: channel.id, text: referenced(typed, picked) }), (message) => {
      if (this.#open === channel.id && !this.#messages.some((m) => m.id === message.id)) {
        this.#messages = [...this.#messages, message].sort((a, b) => a.id - b.id)
      }
    })
    if (!sent && this.draft === '') {
      this.draft = typed
      this.picked = picked
    }
  }

  /** Ask the agent of an error row again. */
  retry(failure: Message): Promise<boolean> {
    return this.#run(this.#rpc.retry({ run: failure.run ?? 0 }), () => {})
  }

  /** Stop a run the person started. */
  stop(run: Run): Promise<boolean> {
    return this.#run(this.#rpc.stop({ run: run.id }), () => {})
  }

  /** Open a sheet: a new channel's name, the open channel's new name, or its details. */
  show(sheet: Sheet, adding: 'people' | 'agents' | null = null): void {
    this.#sheet = sheet
    this.#refused = null
    this.adding = adding
    this.name = sheet === 'rename' ? (this.channel?.name ?? '') : ''
  }

  dismiss(): void {
    this.#sheet = null
    this.#refused = null
    this.adding = null
  }

  /** A name was typed in the sheet: what the backend refused of the last one goes. */
  typeName(name: string): void {
    this.name = name
    this.#refused = null
  }

  /** The name in the sheet can be sent: there is one, and nothing is wrong with it. */
  readonly ready: boolean = $derived(this.name.trim() !== '' && this.nameProblem === null && !this.#busy)

  /** Something was typed in the sheet that leaving it would lose: a new name, or a name other than the channel's. */
  readonly changed: boolean = $derived(
    this.#sheet === 'new' ? this.name.trim() !== '' : this.#sheet === 'rename' ? this.name !== (this.channel?.name ?? '') : false
  )

  /** Start the channel named in the sheet, and open it. The sheet stays when it could not be started. */
  async create(): Promise<void> {
    if (!this.ready) return
    this.#busy = true
    let made: Channel | undefined
    await this.#run(this.#rpc.create({ name: this.name.trim() }), (channel) => (made = channel), (message) => (this.#refused = message))
    this.#busy = false
    if (!made) return
    this.#keep(made)
    this.#sheet = null
    await this.select(made)
  }

  /** Give the open channel the name in the sheet. */
  async rename(): Promise<void> {
    const channel = this.channel
    if (!channel || !this.ready) return
    this.#busy = true
    const renamed = await this.#run(
      this.#rpc.rename({ channel: channel.id, name: this.name.trim() }),
      (changed) => this.#keep(changed),
      (message) => (this.#refused = message)
    )
    this.#busy = false
    if (renamed) this.#sheet = null
  }

  /** Archive the open channel, or bring it back. */
  async archive(archived: boolean): Promise<void> {
    const channel = this.channel
    if (!channel) return
    await this.#run(this.#rpc.archive({ channel: channel.id, archived }), (changed) => this.#keep(changed))
  }

  async addPeople(ids: string[]): Promise<void> {
    const channel = this.channel
    if (!channel || ids.length === 0) return
    await this.#run(this.#rpc.addPeople({ channel: channel.id, people: ids }), (changed) => this.#keep(changed))
  }

  async addAgent(id: string): Promise<void> {
    const channel = this.channel
    if (!channel) return
    await this.#run(this.#rpc.addAgent({ channel: channel.id, agent: id }), (changed) => this.#keep(changed))
  }

  async removeAgent(id: string): Promise<void> {
    const channel = this.channel
    if (!channel) return
    await this.#run(this.#rpc.removeAgent({ channel: channel.id, agent: id }), (changed) => this.#keep(changed))
  }
}
