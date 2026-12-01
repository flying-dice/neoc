import { argsOf, fieldOf, isDirty, LIMITS, NO_DRAFT, problems, variablesOf, type Draft, type Field, type Problem } from './form'
import { byName, filterLabel, isUp, matches, search, splitPartial, statusTitle, summary, type Filter } from './format'

type Outcome = VosApp.Services.Outcome
type Overview = VosApp.Services.Overview
type Restart = VosApp.Services.Restart
type Service = VosApp.Services.Service
type Status = VosApp.Services.Status

/**
 * What the window needs of the backend (the app's private methods on the bus, `_overview` ...: `App.svelte` sends them).
 */
export interface ServicesRpc {
  overview(): Promise<Overview>
  start(params: VosApp.Services.StartParams): Promise<Outcome>
  stop(params: VosApp.Services.StopParams): Promise<Outcome>
  restart(params: VosApp.Services.RestartParams): Promise<Outcome>
  configure(params: VosApp.Services.ConfigureParams): Promise<Outcome>
  register(params: VosApp.Services.RegisterParams): Promise<Outcome>
  unregister(params: VosApp.Services.UnregisterParams): Promise<Outcome>
}
/** Where the window hears that the services changed (`changed`) and that the host came back (`host:reconnected`). */
export interface ServicesEvents {
  on(name: 'changed' | 'host:reconnected', fn: () => void): () => void
}

export type Control = 'start' | 'stop' | 'restart'
/** The column shown when one column fits (below 700 points): the filters, the list, or the service. */
export type Column = 'filters' | 'list' | 'detail'
/** The first answer is awaited, came, or did not come. */
export type Phase = 'loading' | 'ready' | 'failed'

/** A change that did not work, said on the service it was about (or above the form): a title, a sentence, and whether part of it may have been made. */
export interface Banner {
  status: Exclude<Status, 'done'>
  title: string
  message: string
  partial: boolean
}
const bannerOf = (status: Exclude<Status, 'done'>, message: string): Banner => ({ status, title: statusTitle(status), ...splitPartial(message) })

export type { Draft, Field, Problem }

/** How often the list is asked again while the window is open: the list is never more than this behind the machine. */
export const FRESHNESS_MS = 5000

const NOTHING: Overview = {
  manager: { available: true, problem: '', kind: '', level: 'system', installOptions: [], configurable: [], reported: [] },
  services: []
}
const messageOf = (e: unknown): string => (e instanceof Error ? e.message : String(e))

/**
 * One window's services. The services are the operating system's (decision 002): every call answers with the whole
 * overview and this holds the last one. What is the window's own is here: the filter, the search, the open service, the
 * column shown when narrow, what is in flight, what each change ended in, the description being edited, and the New
 * Service form.
 */
export class Services {
  // `raw`: the overview is replaced whole by each answer, never edited in place
  #overview = $state.raw<Overview>(NOTHING)
  #phase = $state<Phase>('loading')
  #loadFailure = $state<string | null>(null)
  #filter = $state<Filter>('all')
  #query = $state('')
  #selected = $state<string | null>(null)
  // the open service stays listed after a change on it, until another choice (decision 009)
  #pinned = $state<string | null>(null)
  #column = $state<Column>('filters')
  // the person went back to the filters themselves: they stay there whatever the list says
  #wentBack = $state(false)
  #pending = $state.raw<ReadonlySet<string>>(new Set())
  #banners = $state.raw<Readonly<Record<string, Banner>>>({})
  // the open service was removed elsewhere: said where it was, not recreated
  #notice = $state<string | null>(null)
  #descDraft = $state<string | null>(null)
  #descError = $state<string | null>(null)
  #sheet = $state.raw<Draft | null>(null)
  #sheetBanner = $state.raw<Banner | null>(null)
  // a refusal of the manager that names a field of the form: said under that field
  #sheetRefusal = $state.raw<Problem | null>(null)
  // the fields judged so far: a field is judged when the person leaves it, or tries to register (FORM-22)
  #judged = $state.raw<ReadonlySet<Field>>(new Set())
  #discarding = $state(false)
  #asking = $state<string | null>(null)
  // the service being unregistered: gone from the next overview because it was asked for, not removed elsewhere
  #removing: string | null = null

  readonly #rpc: ServicesRpc
  readonly #events: ServicesEvents

  constructor(rpc: ServicesRpc, events: ServicesEvents) {
    this.#rpc = rpc
    this.#events = events
  }

  // ---- what the machine has

  get manager(): Overview['manager'] {
    return this.#overview.manager
  }
  /** Every service, by name. */
  readonly all: readonly Service[] = $derived([...this.#overview.services].sort(byName))
  get phase(): Phase {
    return this.#phase
  }
  get loaded(): boolean {
    return this.#phase === 'ready'
  }
  /** Why the first answer did not come (the host's words). */
  get loadFailure(): string | null {
    return this.#loadFailure
  }
  /** A service can be registered: the machine has a manager and it answered. */
  get canRegister(): boolean {
    return this.loaded && this.manager.available
  }
  /** What can be changed of a service (`autostart`, `restart`, `description`). */
  changes(option: string): boolean {
    return this.manager.configurable.includes(option)
  }
  /** None of the settings shown can be changed with this manager. */
  get readOnly(): boolean {
    return !['autostart', 'restart', 'description'].some((option) => this.changes(option))
  }
  /** What a service can be registered with. */
  keeps(option: string): boolean {
    return this.manager.installOptions.includes(option)
  }
  count(filter: Filter): number {
    return this.#overview.services.filter((s) => matches(s, filter)).length
  }

  // ---- the window's own

  get filter(): Filter {
    return this.#filter
  }
  get title(): string {
    return filterLabel(this.#filter)
  }
  get query(): string {
    return this.#query
  }
  /** A search narrows the list; an open service is not kept by a search (story 003). */
  set query(query: string) {
    this.#query = query
    this.#pinned = null
  }
  /**
   * The column shown when one fits. While loading, after a failed load, with no manager or no services, the list says
   * so in place of the filters (they would all read 0), until the person goes back to the filters.
   */
  get column(): Column {
    const nothing = this.#phase !== 'ready' || !this.manager.available || this.#overview.services.length === 0
    return this.#column === 'filters' && nothing && !this.#wentBack ? 'list' : this.#column
  }
  /** The services of the filter that match the search, and the open service after a change on it. */
  readonly visible: readonly Service[] = $derived(this.all.filter((s) => s.label === this.#pinned || (matches(s, this.#filter) && search(s, this.#query))))
  readonly summary: string = $derived(summary(this.visible, this.#filter))
  /** The open service; none once the machine no longer has it. */
  readonly service: Service | undefined = $derived(this.#overview.services.find((s) => s.label === this.#selected))
  get notice(): string | null {
    return this.#notice
  }
  /** A call is in flight for this service. */
  busy(label: string): boolean {
    return this.#pending.has(label)
  }
  /** What the last change of this service ended in, when it did not work. */
  bannerOf(label: string): Banner | undefined {
    return this.#banners[label]
  }
  dismissBanner(label: string): void {
    const { [label]: _gone, ...rest } = this.#banners
    this.#banners = rest
  }

  #take(overview: Overview): void {
    this.#overview = overview
    this.#phase = 'ready'
    this.#loadFailure = null
    const open = this.#selected
    if (open !== null && !overview.services.some((s) => s.label === open)) {
      this.#selected = null
      this.#pinned = null
      this.#descDraft = null
      this.#descError = null
      this.dismissBanner(open)
      if (this.#asking === open) this.#asking = null
      if (open !== this.#removing) this.#notice = `“${open}” is not there any more.`
      if (this.#column === 'detail') this.#column = 'list'
    }
    if (this.#asking !== null && !overview.services.some((s) => s.label === this.#asking)) this.#asking = null
  }

  /** Ask the operating system how things are now. A failed first ask is said; a failed later one keeps the list. */
  async load(): Promise<void> {
    if (this.#phase === 'failed') this.#phase = 'loading'
    try {
      this.#take(await this.#rpc.overview())
    } catch (e) {
      if (this.#phase !== 'ready') {
        this.#phase = 'failed'
        this.#loadFailure = messageOf(e)
      }
    }
  }

  /**
   * Hear the host while the window is open, and ask again every `every` milliseconds (not while a change is in flight,
   * whose answer brings the overview anyway). Returns a function that stops both.
   */
  listen(every = FRESHNESS_MS): () => void {
    const again = (): void => void this.load()
    const stops = [this.#events.on('changed', again), this.#events.on('host:reconnected', again)]
    const timer = setInterval(() => {
      if (this.#pending.size === 0 && this.#phase === 'ready') void this.load()
    }, every)
    return () => {
      clearInterval(timer)
      stops.forEach((stop) => stop())
    }
  }

  // ---- choosing

  /** Show a filter's services. A filter that leaves out the open service closes it. */
  chooseFilter(filter: Filter): void {
    this.#pinned = null
    this.#filter = filter
    this.#column = 'list'
    if (this.service && !matches(this.service, filter)) this.#selected = null
  }

  /** Open a service. An edited description of the one open before is saved first. */
  choose(label: string): void {
    if (this.descriptionDirty) void this.commitDescription()
    this.#pinned = null
    this.#selected = label
    this.#column = 'detail'
    this.#descDraft = null
    this.#descError = null
    this.#notice = null
  }

  /** One column back, when one column fits. */
  back(): void {
    this.#column = this.column === 'detail' ? 'list' : 'filters'
    if (this.#column === 'filters') this.#wentBack = true
  }

  // ---- changing a service

  /** Run a change of `label`; its banner says what it ended in. It never rejects. */
  async #change(label: string, call: () => Promise<Outcome>): Promise<boolean> {
    this.#pending = new Set([...this.#pending, label])
    this.#notice = null
    try {
      const outcome = await call()
      this.#take(outcome.overview)
      if (outcome.status === 'done') {
        this.dismissBanner(label)
        if (label === this.#selected) this.#pinned = label
        return true
      }
      if (outcome.overview.services.some((s) => s.label === label)) this.#banners = { ...this.#banners, [label]: bannerOf(outcome.status, outcome.message) }
      return false
    } catch (e) {
      // the host did not answer (its rejection is recorded by the bridge): said on the service, nothing changed here
      this.#banners = { ...this.#banners, [label]: bannerOf('failed', messageOf(e)) }
      return false
    } finally {
      this.#pending = new Set([...this.#pending].filter((l) => l !== label))
    }
  }

  control(label: string, action: Control): Promise<boolean> {
    return this.#change(label, () => this.#rpc[action]({ label }))
  }
  /** Stop a service that is up, start one that is not. */
  toggle(service: Service): Promise<boolean> {
    return this.control(service.label, isUp(service) ? 'stop' : 'start')
  }

  /** Change settings of a service: only those given change (story 006). */
  configure(label: string, change: { autostart?: boolean; description?: string; restart?: Restart }): Promise<boolean> {
    return this.#change(label, () => this.#rpc.configure({ label, ...change }))
  }

  // ---- the description, edited in place (decision 010)

  /** The description as typed, while it is edited. */
  get descDraft(): string | null {
    return this.#descDraft
  }
  get descError(): string | null {
    return this.#descError
  }
  /** What is typed differs from the description the service has. */
  get descriptionDirty(): boolean {
    return this.#descDraft !== null && this.#descDraft !== (this.service?.description ?? '')
  }
  editDescription(text: string): void {
    this.#descDraft = text
    this.#descError = null
  }
  /** Return, Save, leaving the field or choosing another service: the description is saved when it differs. */
  async commitDescription(): Promise<boolean> {
    const service = this.service
    const draft = this.#descDraft
    if (!service || draft === null) return false
    if (!this.descriptionDirty) {
      this.#descDraft = null
      return false
    }
    if (draft.length > LIMITS.description) {
      this.#descError = `Use ${LIMITS.description} characters or fewer.`
      return false
    }
    this.#descError = null
    const done = await this.configure(service.label, { description: draft.trim() })
    if (done && this.#selected === service.label && this.#descDraft === draft) this.#descDraft = null
    return done
  }
  /** Escape: the description goes back to what the service has. */
  revertDescription(): void {
    this.#descDraft = null
    this.#descError = null
  }

  // ---- registering (story 007)

  /** The New Service form is open, with what is typed in it. */
  get sheet(): Draft | null {
    return this.#sheet
  }
  get sheetBanner(): Banner | null {
    return this.#sheetBanner
  }
  /** A service is being registered. */
  get adding(): boolean {
    return this.#pending.has('')
  }
  /** Every problem of what is typed, in the order of the form. */
  readonly problems: readonly Problem[] = $derived(this.#sheet ? problems(this.#sheet, this.#overview.services.map((s) => s.label), (o) => this.keeps(o)) : [])
  /** The one problem said: the first among the fields judged so far, or the manager's refusal of a field. */
  get shownProblem(): Problem | null {
    return this.#sheetRefusal ?? this.problems.find((p) => this.#judged.has(p.field)) ?? null
  }
  /** Register is there once a name and a program are typed and nothing typed is wrong. */
  get sheetReady(): boolean {
    const draft = this.#sheet
    return draft !== null && draft.label.trim() !== '' && draft.program.trim() !== '' && this.problems.length === 0 && this.canRegister && !this.adding
  }
  /** Something is typed in the form. */
  get changed(): boolean {
    return this.#sheet !== null && isDirty(this.#sheet)
  }
  /** The person asked to leave the form with something typed, and has not said whether to keep it. */
  get discarding(): boolean {
    return this.#discarding
  }

  openRegister(): void {
    if (!this.canRegister) return
    this.#sheet = { ...NO_DRAFT }
    this.#sheetBanner = null
    this.#sheetRefusal = null
    this.#judged = new Set()
    this.#discarding = false
  }
  edit(change: Partial<Draft>): void {
    if (!this.#sheet) return
    this.#sheet = { ...this.#sheet, ...change }
    this.#sheetBanner = null
    this.#sheetRefusal = null
  }
  dismissSheetBanner(): void {
    this.#sheetBanner = null
  }
  /** The person left a field: it is judged from now on. */
  judge(field: Field): void {
    if (!this.#judged.has(field)) this.#judged = new Set([...this.#judged, field])
  }

  /** Register what is typed. The service is created stopped and opened (decision 006); a refusal keeps the form and what was typed. */
  async register(): Promise<boolean> {
    const draft = this.#sheet
    if (!draft) return false
    this.#judged = new Set(this.problems.map((p) => p.field))
    if (!this.sheetReady) return false
    const label = draft.label.trim()
    const args = argsOf(draft)
    const environment = variablesOf(draft)
    const delay = draft.restartDelay.trim()
    const params: VosApp.Services.RegisterParams = {
      label,
      program: draft.program.trim(),
      ...(args.length > 0 && this.keeps('args') ? { args } : {}),
      ...(draft.description.trim() !== '' && this.keeps('description') ? { description: draft.description.trim() } : {}),
      ...(draft.workingDirectory.trim() !== '' && this.keeps('working_directory') ? { workingDirectory: draft.workingDirectory.trim() } : {}),
      ...(environment.length > 0 && this.keeps('environment') ? { environment } : {}),
      ...(this.keeps('autostart') ? { autostart: draft.autostart } : {}),
      ...(this.keeps('restart') ? { restart: draft.restart } : {}),
      ...(delay !== '' && this.keeps('restart_delay_secs') ? { restartDelaySecs: Number(delay) } : {})
    }
    this.#pending = new Set([...this.#pending, ''])
    try {
      const outcome = await this.#rpc.register(params)
      this.#take(outcome.overview)
      if (outcome.status === 'done') {
        this.#sheet = null
        this.#discarding = false
        // registering clears a search and a filter that would hide the new service
        this.#query = ''
        this.#filter = 'all'
        this.choose(label)
        return true
      }
      const field = outcome.status === 'invalid' ? fieldOf(outcome.message) : undefined
      if (field) this.#sheetRefusal = { field, message: outcome.message }
      else this.#sheetBanner = bannerOf(outcome.status, outcome.message)
      return false
    } catch (e) {
      this.#sheetBanner = bannerOf('failed', messageOf(e))
      return false
    } finally {
      this.#pending = new Set([...this.#pending].filter((l) => l !== ''))
    }
  }

  /** Cancel, or Escape: leave the form at once, or, with something typed in it, ask first (story 008). */
  cancelRegister(): void {
    if (this.changed) this.#discarding = true
    else this.closeRegister()
  }
  keepEditing(): void {
    this.#discarding = false
  }
  /** Leave the form, and what is typed in it. */
  closeRegister(): void {
    this.#sheet = null
    this.#sheetBanner = null
    this.#sheetRefusal = null
    this.#discarding = false
  }

  // ---- unregistering (story 009)

  /** The service the person is asked about before it is removed. */
  get asking(): Service | undefined {
    return this.#overview.services.find((s) => s.label === this.#asking)
  }
  askUnregister(label: string): void {
    this.#asking = label
  }
  keep(): void {
    this.#asking = null
  }
  /** The answer was Unregister. */
  async unregister(): Promise<boolean> {
    const service = this.asking
    if (!service) return false
    this.#asking = null
    this.#removing = service.label
    try {
      const done = await this.#change(service.label, () => this.#rpc.unregister({ label: service.label }))
      if (done) {
        this.dismissBanner(service.label)
        if (this.#selected === service.label) {
          this.#selected = null
          this.#column = 'list'
        }
      }
      return done
    } finally {
      this.#removing = null
    }
  }
}
