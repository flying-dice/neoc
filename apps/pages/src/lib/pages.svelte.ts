type Engine = VosApp.Pages.Engine
type Logs = VosApp.Pages.Logs
type Overview = VosApp.Pages.Overview
type Server = VosApp.Pages.Server
type Settings = VosApp.Pages.Settings
type Site = VosApp.Pages.Site
import { hostnamesOf, portOf, portProblem, refusedField, type SiteField } from './format'

/**
 * What the window needs of the backend: the overview, each way of changing it, and the server's log (the app's private
 * methods on the bus, `_overview` ...: `App.svelte` sends them).
 */
export interface PagesRpc {
  overview(): Promise<Overview>
  connect(params: VosApp.Pages.ConnectParams): Promise<Overview>
  apply(): Promise<Overview>
  saveSettings(params: VosApp.Pages.SaveSettingsParams): Promise<Overview>
  addSite(params: VosApp.Pages.CreateSiteParams): Promise<Overview>
  updateSite(params: VosApp.Pages.UpdateSiteParams): Promise<Overview>
  setSiteEnabled(params: VosApp.Pages.SetSiteEnabledParams): Promise<Overview>
  removeSite(params: VosApp.Pages.DeleteSiteParams): Promise<Overview>
  logs(params?: VosApp.Pages.LogsParams): Promise<Logs>
}
/**
 * What the window needs of the host: where it hears that the server changed (the backend's `changed`, and the host's
 * `host:reconnected`), and a site opened outside the app.
 */
export interface PagesHost {
  on(name: 'changed' | 'host:reconnected', fn: () => void): () => void
  open_link(url: string): Promise<void>
}

/** What of the server is looked at. */
export type Tab = 'sites' | 'settings' | 'log'

/** A site as it is typed, before it is saved: the port and the hostnames are text until then. */
export interface SiteDraft {
  name: string
  folder: string
  port: string
  hostnames: string
}

/** The site that is being typed: a new one, or one of the list being changed. */
export interface Editing {
  /** The id of the site being changed; nothing for a new one. */
  site: number | null
  draft: SiteDraft
}

/** The backend refused what it was sent (`ctx:fail`), as against a call that could not be made at all. */
const isRefusal = (e: unknown): boolean => (e as { code?: unknown } | null)?.code === -32010

const messageOf = (e: unknown): string => (e instanceof Error ? e.message : String(e))

const NOTHING: Overview = {
  engine: { reachable: false, version: '', host: '', problem: '' },
  server: { wanted: false, state: 'absent', status: '', current: false, image: '', problem: '' },
  settings: { port: 80 },
  sites: []
}

const NO_SITE: SiteDraft = { name: '', folder: '', port: '', hostnames: '' }

const draftOf = (site: Site): SiteDraft => ({
  name: site.name,
  folder: site.folder,
  port: site.port > 0 ? String(site.port) : '',
  hostnames: site.hostnames.join(', ')
})

/**
 * One window's Pages. The server, its settings and the sites are the backend's: every change is a call that answers
 * with the whole overview, and this holds the last one. What is the window's own is here: what is typed and not yet
 * sent, which tab is in front, and what is in flight.
 */
export class Pages {
  // `raw`: the overview is replaced whole by each answer, never edited in place
  #overview = $state.raw<Overview>(NOTHING)
  // nothing has been read yet: the window says so instead of "Docker is not running"
  #loaded = $state(false)
  // why the last call failed: the backend's own message, or the host's. It stays until a call works
  #failure = $state<string | null>(null)
  #tab = $state<Tab>('sites')
  // the container is being made, started or removed: it can take as long as pulling the image does
  #working = $state(false)
  // the ids of the sites a call is in flight for
  #busy = $state.raw<ReadonlySet<number>>(new Set())
  #editing = $state.raw<Editing | null>(null)
  // the person asked to leave the form with something changed in it, and has not said whether to keep it
  #leaving = $state(false)
  // what the backend refused of the site as it was sent: it goes when the site is typed again
  #refused = $state<string | null>(null)
  // the same for the shared port
  #portRefused = $state<string | null>(null)
  // what is typed for the shared port; nothing while it is as it is kept
  #port = $state<string | null>(null)
  #logs = $state.raw<Logs | null>(null)
  /** What is typed as the address of another Docker. */
  hostDraft = $state('')

  readonly #rpc: PagesRpc
  readonly #host: PagesHost

  constructor(rpc: PagesRpc, host: PagesHost) {
    this.#rpc = rpc
    this.#host = host
  }

  get engine(): Engine {
    return this.#overview.engine
  }
  get server(): Server {
    return this.#overview.server
  }
  /** The settings as they are kept. */
  get settings(): Settings {
    return this.#overview.settings
  }
  get sites(): readonly Site[] {
    return this.#overview.sites
  }
  /** The first answer has arrived. */
  get loaded(): boolean {
    return this.#loaded
  }
  get failure(): string | null {
    return this.#failure
  }
  get tab(): Tab {
    return this.#tab
  }
  /** The container is being made, started or removed. */
  get working(): boolean {
    return this.#working
  }
  /** The site that is being typed; nothing while the list is shown. */
  get editing(): Editing | null {
    return this.#editing
  }
  /** The person asked to leave the form with something changed in it, and has not said whether to keep it. */
  get leaving(): boolean {
    return this.#leaving
  }
  set leaving(leaving: boolean) {
    this.#leaving = leaving
  }
  /** The backend's word on the site that was sent and not saved. */
  get refused(): string | null {
    return this.#refused
  }
  /** The field of the site the backend's refusal is about, when its words say. */
  get refusedField(): SiteField | null {
    return this.#refused === null ? null : refusedField(this.#refused)
  }
  /** The backend's word on the shared port that was sent and not saved. */
  get portRefused(): string | null {
    return this.#portRefused
  }
  /** The server's log, once it is read; nothing while the server has no container. */
  get logs(): Logs | null {
    return this.#logs
  }

  /** The shared port as it is typed: what is kept, until something is. */
  readonly portDraft: string = $derived(this.#port ?? String(this.#overview.settings.port))
  /** What is typed of the site is not what it was: leaving the form would lose that. */
  readonly siteChanged: boolean = $derived.by(() => {
    const editing = this.#editing
    if (!editing) return false
    const site = editing.site === null ? undefined : this.#overview.sites.find((s) => s.id === editing.site)
    const was = site ? draftOf(site) : NO_SITE
    const { name, folder, port, hostnames } = editing.draft
    return name !== was.name || folder !== was.folder || port !== was.port || hostnames !== was.hostnames
  })
  /** A site is typed that can be sent: a name, a folder and a way to reach it, and a port that is one. */
  readonly siteReady: boolean = $derived.by(() => {
    const draft = this.#editing?.draft
    if (!draft) return false
    const unfinished = draft.name.trim() === '' || draft.folder.trim() === '' || (draft.port.trim() === '' && draft.hostnames.trim() === '')
    return !unfinished && portProblem(draft.port) === null
  })
  /** The shared port is typed and not saved. */
  readonly settingsChanged: boolean = $derived(this.#port !== null && portOf(this.#port) !== this.#overview.settings.port)
  /** New lines may arrive for what is shown: the log of a server that runs. */
  readonly following: boolean = $derived(this.#tab === 'log' && this.#overview.server.state === 'running')

  /** A call is in flight for this site. */
  busy(site: Site): boolean {
    return this.#busy.has(site.id)
  }

  /** Take an answer of the backend as how things are now. */
  #take(overview: Overview): void {
    this.#overview = overview
    // the address field starts as what is chosen
    if (!this.#loaded) this.hostDraft = overview.engine.host
    this.#loaded = true
  }

  /**
   * Run a call that answers with the overview. It never rejects: a failure is kept, to be shown. What the backend
   * refused of what was typed goes to `refused`, to be said where it was typed; everything else is the window's.
   */
  async #show(call: () => Promise<Overview>, refused?: (message: string) => void): Promise<boolean> {
    try {
      this.#take(await call())
      this.#failure = null
      return true
    } catch (e) {
      if (refused && isRefusal(e)) refused(messageOf(e))
      else this.#failure = messageOf(e)
      return false
    }
  }

  /** The same, for a call that may make the container again: the window says it is working. */
  async #change(call: () => Promise<Overview>, refused?: (message: string) => void): Promise<boolean> {
    this.#working = true
    try {
      return await this.#show(call, refused)
    } finally {
      this.#working = false
    }
  }

  /** The same, for a call about one site: its row says so. */
  async #changeSite(site: Site, call: () => Promise<Overview>): Promise<boolean> {
    this.#busy = new Set([...this.#busy, site.id])
    try {
      return await this.#change(call)
    } finally {
      this.#busy = new Set([...this.#busy].filter((id) => id !== site.id))
    }
  }

  /** Read how things are. */
  async load(): Promise<void> {
    await this.#show(() => this.#rpc.overview())
  }

  /**
   * Hear the backend while the window is open: the container changed (it crashed, it was stopped in a terminal), the
   * sites did (another window, an agent), or the host connection came back (a change made while it was away
   * reached nobody). Returns a function that stops listening.
   */
  listen(): () => void {
    const again = (): void => {
      void this.load()
      void this.refreshLog()
    }
    const stops = [this.#host.on('changed', again), this.#host.on('host:reconnected', again)]
    return () => stops.forEach((stop) => stop())
  }

  /** Make the container again and start it: the way out when the server is not running. */
  apply(): Promise<boolean> {
    return this.#change(() => this.#rpc.apply())
  }

  /** Open one of a site's addresses outside the app. A host that will not is said, like any failure. */
  async open(url: string): Promise<void> {
    try {
      await this.#host.open_link(url)
    } catch (e) {
      this.#failure = messageOf(e)
    }
  }

  /** Start typing a new site. */
  startAdding(): void {
    this.#editing = { site: null, draft: NO_SITE }
    this.#refused = null
    this.#leaving = false
  }

  /** Start changing a site of the list. */
  startEditing(site: Site): void {
    this.#editing = { site: site.id, draft: draftOf(site) }
    this.#refused = null
    this.#leaving = false
  }

  /** Type something of the site that is being typed. */
  editSite(change: Partial<SiteDraft>): void {
    if (this.#editing) this.#editing = { ...this.#editing, draft: { ...this.#editing.draft, ...change } }
    this.#refused = null
  }

  /** Forget what is typed of the site, and show the list again. */
  cancelEditing(): void {
    this.#editing = null
    this.#leaving = false
    this.#refused = null
  }

  /** Cancel, or Escape: leave the form at once, or, with something changed in it, ask first. */
  leave(): void {
    if (this.siteChanged) this.#leaving = true
    else this.cancelEditing()
  }

  /**
   * Save the site that is typed; the list is shown again once it is. A port that is none is not sent: the form says
   * so as it is typed, and Save cannot be pressed. What the backend refuses stays with the form.
   */
  async saveSite(): Promise<boolean> {
    const editing = this.#editing
    if (!editing) return false
    const { name, folder, port: typed, hostnames } = editing.draft
    const port = typed.trim() === '' ? 0 : portOf(typed)
    if (port === undefined) return false
    const given = { name: name.trim(), folder: folder.trim(), port, hostnames: hostnamesOf(hostnames) }
    const id = editing.site
    this.#refused = null
    const saved = await this.#change(
      () => (id === null ? this.#rpc.addSite(given) : this.#rpc.updateSite({ site: id, ...given })),
      (message) => (this.#refused = message)
    )
    if (saved) this.cancelEditing()
    return saved
  }

  /** Turn a site on or off. */
  setSiteEnabled(site: Site, enabled: boolean): Promise<boolean> {
    return this.#changeSite(site, () => this.#rpc.setSiteEnabled({ site: site.id, enabled }))
  }

  /** Stop hosting a site and forget it; the form it was changed in is left. */
  async removeSite(site: Site): Promise<boolean> {
    const removed = await this.#changeSite(site, () => this.#rpc.removeSite({ site: site.id }))
    if (removed && this.#editing?.site === site.id) this.cancelEditing()
    return removed
  }

  /** Type the shared port. */
  editPort(typed: string): void {
    this.#port = typed
    this.#portRefused = null
  }

  /** Forget what is typed of the settings. */
  resetSettings(): void {
    this.#port = null
    this.#portRefused = null
  }

  /** The shared port is typed and is one: it can be saved. */
  readonly settingsReady: boolean = $derived(this.settingsChanged && portOf(this.portDraft) !== undefined)

  /** Save the shared port that is typed. A port that is none is not sent: the form says so as it is typed. What the backend refuses stays with the form. */
  async saveSettings(): Promise<boolean> {
    const port = portOf(this.portDraft)
    if (port === undefined) return false
    this.#portRefused = null
    const saved = await this.#change(
      () => this.#rpc.saveSettings({ port }),
      (message) => (this.#portRefused = message)
    )
    if (saved) this.resetSettings()
    return saved
  }

  /** Run the server in the Docker at the address that is typed; empty is this machine's own. */
  async connect(): Promise<void> {
    if (await this.#show(() => this.#rpc.connect({ host: this.hostDraft.trim() }))) this.hostDraft = this.engine.host
  }

  /** Look at the sites, the settings or the log. */
  async show(tab: Tab): Promise<void> {
    this.#tab = tab
    await this.refreshLog()
  }

  /** Read the log again while it is what is shown. A server with no container has none: that is not a failure. */
  async refreshLog(): Promise<void> {
    if (this.#tab !== 'log') return
    if (this.server.state === 'absent') {
      this.#logs = null
      return
    }
    try {
      const logs = await this.#rpc.logs()
      if (this.#tab === 'log') this.#logs = logs
    } catch (e) {
      if (this.#tab === 'log') this.#failure = messageOf(e)
    }
  }
}
