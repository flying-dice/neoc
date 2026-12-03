import { dayOf } from './dates'
import { checkListName, checkNotes, checkTitle } from './rules'
import { COLORS, SMART, listView, sameView, shown, smart, type SmartId, type View } from './views'

type Board = VosApp.Todos.Board
type Color = VosApp.Todos.Color
type List = VosApp.Todos.List
type Todo = VosApp.Todos.Todo

/**
 * What the window needs of the backend: the board, and each way of changing it (the app's private methods on the bus,
 * `_board`, `_add_list` ...: `App.svelte` sends them).
 */
export interface TodosRpc {
  board(): Promise<Board>
  addList(params: VosApp.Todos.AddListParams): Promise<Board>
  removeList(params: VosApp.Todos.RemoveListParams): Promise<Board>
  add(params: VosApp.Todos.AddParams): Promise<Board>
  update(params: VosApp.Todos.UpdateParams): Promise<Board>
  toggle(params: VosApp.Todos.ToggleParams): Promise<Board>
  remove(params: VosApp.Todos.RemoveParams): Promise<Board>
}
/** Where the window hears that the todos changed: the backend's `todos_changed`, and the host's `host:reconnected`. */
export interface TodosEvents {
  on(name: 'todos_changed' | 'host:reconnected', fn: () => void): () => void
}

/** Which column a window too narrow for more than one shows (decision 007). */
export type Column = 'lists' | 'todos' | 'detail'
/** The New List sheet: the name typed and the colour chosen. */
export interface ListForm {
  name: string
  color: Color
}
/** The Due sheet: the todo it is for and the day chosen so far (empty: no day). Save keeps it, Cancel nothing. */
export interface DueDraft {
  todo: number
  value: string
}
export interface TodosOptions {
  /** The person's clock: it decides which day is today. */
  now?: () => Date
  /** How long Undo is offered after a delete, at the least (decision 005). */
  undoMs?: number
}

const messageOf = (e: unknown): string => (e instanceof Error ? e.message : String(e))

/**
 * One window's Todos. The lists and the todos are the backend's: every change is a call that answers with the whole
 * board, and this holds the last one. What is the window's own is here: which list is shown, which todo is open, which
 * column a narrow window shows, the sheets, what is being typed, and the delete that can still be undone.
 *
 * A deleted todo leaves the window at once, but the backend is told only when Undo is no longer offered (the offer
 * runs out, is dismissed, another todo is deleted, or the window goes away): so Undo puts it back exactly where it was,
 * with nothing about it changed, through the backend's unchanged methods.
 */
export class Todos {
  // `raw`: the board is replaced whole by each answer, never edited in place
  #board = $state.raw<Board>({ lists: [], todos: [] })
  #loaded = $state(false)
  // why the first read failed: the window has nothing to show but that
  #loadFailure = $state<string | null>(null)
  // why the last change failed (the banner). It stays until Retry, another list, or a change that works
  #failure = $state<string | null>(null)
  #view = $state.raw<View>(smart('today'))
  #column = $state<Column>('lists')
  #selected = $state<number | null>(null)
  #today = $state('')
  // the deleted todo Undo can still bring back
  #pending = $state.raw<Todo | null>(null)
  #timer: ReturnType<typeof setTimeout> | undefined
  #deadline = 0
  #held = false

  /** What is being typed as the next todo. */
  draft = $state('')
  listForm = $state<ListForm | null>(null)
  dueDraft = $state<DueDraft | null>(null)
  /** The list whose deletion is being asked about. */
  deleting = $state<number | null>(null)
  /** What a screen reader is told next (a delete, Undo, a failure). */
  announcement = $state('')

  readonly #rpc: TodosRpc
  readonly #events: TodosEvents
  readonly #now: () => Date
  readonly #undoMs: number

  constructor(rpc: TodosRpc, events: TodosEvents, options: TodosOptions = {}) {
    this.#rpc = rpc
    this.#events = events
    this.#now = options.now ?? (() => new Date())
    this.#undoMs = options.undoMs ?? 10_000
    this.#today = dayOf(this.#now())
  }

  get lists(): readonly List[] {
    return this.#board.lists
  }
  get view(): View {
    return this.#view
  }
  get column(): Column {
    return this.#column
  }
  /** Today, as `2026-06-09`. */
  get today(): string {
    return this.#today
  }
  get loaded(): boolean {
    return this.#loaded
  }
  get loadFailure(): string | null {
    return this.#loadFailure
  }
  get failure(): string | null {
    return this.#failure
  }
  /** The deleted todo Undo is offered for. */
  get pending(): Todo | null {
    return this.#pending
  }
  get selected(): number | null {
    return this.#selected
  }

  // the board as the window shows it: without the todo whose delete can still be undone
  readonly #live: Todo[] = $derived(this.#board.todos.filter((t) => t.id !== this.#pending?.id))

  /** The list that is shown, when it is one of the person's own. */
  readonly list: List | undefined = $derived(
    this.#view.kind === 'list' ? this.#board.lists.find((l) => l.id === this.#view.id) : undefined
  )
  /** The name of what is shown. */
  readonly title: string = $derived.by(() => {
    const view = this.#view
    return view.kind === 'smart' ? (SMART.find((s) => s.id === view.id)?.name ?? '') : (this.list?.name ?? '')
  })
  /** The todos of the view that is shown, in its order. */
  readonly todos: Todo[] = $derived(shown(this.#live, this.#view, this.#today))
  /** The open todo. */
  readonly todo: Todo | null = $derived(this.#live.find((t) => t.id === this.#selected) ?? null)
  /** How many todos each smart list holds. */
  readonly counts: Readonly<Record<SmartId, number>> = $derived.by(() => {
    const count = (id: SmartId): number => shown(this.#live, smart(id), this.#today).length
    return { today: count('today'), scheduled: count('scheduled'), all: count('all'), flagged: count('flagged'), completed: count('completed') }
  })
  /** How many todos are still to do in each list, by the list's id. */
  readonly remaining: ReadonlyMap<number, number> = $derived.by(() => {
    const left = new Map<number, number>()
    for (const todo of this.#live) if (!todo.done) left.set(todo.list, (left.get(todo.list) ?? 0) + 1)
    return left
  })
  /** Smart lists mix lists, so each row says which list it is in; a list's own rows do not need to. */
  readonly mixed: boolean = $derived(this.#view.kind === 'smart')
  /** Whether the new-todo field is offered: not among the completed ones, and there is a list to put a todo in. */
  readonly addable: boolean = $derived(!sameView(this.#view, smart('completed')) && this.#board.lists.length > 0)
  /** Why what is typed cannot be added, or null. */
  readonly draftError: string | null = $derived(checkTitle(this.draft))
  readonly canAdd: boolean = $derived(this.addable && this.draft.trim() !== '' && this.draftError === null)
  /** The list a new todo goes into (decision 006): the one shown, else the first. */
  readonly target: List | undefined = $derived(this.list ?? this.#board.lists[0])
  /** Delete List is offered inside a list of the person's own, when it is not the last one. */
  readonly canDeleteList: boolean = $derived(this.list !== undefined && this.#board.lists.length > 1)
  /** The colour a new list is offered: the next in turn. */
  readonly nextColor: Color = $derived(COLORS[this.#board.lists.length % COLORS.length] ?? 'blue')
  readonly listFormError: string | null = $derived(
    this.listForm === null ? null : checkListName(this.listForm.name, this.#board.lists.map((l) => l.name))
  )
  readonly listFormCanSave: boolean = $derived(this.listForm !== null && this.listForm.name.trim() !== '' && this.listFormError === null)

  /** The name of the list a todo is in. */
  listName(todo: Todo): string {
    return this.#board.lists.find((l) => l.id === todo.list)?.name ?? ''
  }
  listOf(todo: Todo): List | undefined {
    return this.#board.lists.find((l) => l.id === todo.list)
  }
  /** How many todos (open or done) a list holds: what deleting it deletes. */
  holds(list: number): number {
    return this.#live.filter((t) => t.list === list).length
  }

  /** The sentence under an empty list. */
  get emptyMessage(): string {
    if (this.#board.lists.length === 0) return 'Add a list to keep todos in.'
    if (sameView(this.#view, smart('completed'))) return 'Nothing has been completed yet.'
    if (this.#view.kind === 'smart' && this.#view.id !== 'all') return 'Nothing here yet. Add a todo in a list, or give one a day or a flag.'
    return 'Type one below.'
  }

  /** The open todo is always in the list shown (NAV-02): one that left it closes. A list that went shows All. */
  #normalize(): void {
    const view = this.#view
    if (view.kind === 'list' && !this.#board.lists.some((l) => l.id === view.id)) this.#view = smart('all')
    if (this.#selected !== null && !this.todos.some((t) => t.id === this.#selected)) this.#selected = null
  }

  /** Run a call that answers with the board. It never rejects: a failure is kept, to be shown. */
  async #show(call: Promise<Board>): Promise<boolean> {
    try {
      const board = await call
      this.#board = board
      this.#today = dayOf(this.#now())
      this.#loaded = true
      this.#loadFailure = null
      this.#failure = null
      // the deleted todo went with its list (deleted here, or elsewhere): there is nothing to undo
      const pending = this.#pending
      if (pending && !board.lists.some((l) => l.id === pending.list)) this.#drop()
      this.#normalize()
      return true
    } catch (e) {
      const message = messageOf(e)
      if (this.#loaded) {
        this.#failure = message
        this.announcement = message
      } else this.#loadFailure = message
      return false
    }
  }

  /** Read the board. */
  async load(): Promise<void> {
    await this.#show(this.#rpc.board())
  }

  /** Try again after a failure: the banner goes and the board is read again. */
  async retry(): Promise<void> {
    this.#failure = null
    this.#loadFailure = null
    await this.load()
  }

  /**
   * Hear the backend while the window is open: an agent changed the todos, or the host connection came back (a change
   * made while it was away reached nobody). Returns a function that stops listening.
   */
  listen(): () => void {
    const stops = [
      this.#events.on('todos_changed', () => void this.load()),
      this.#events.on('host:reconnected', () => void this.load())
    ]
    return () => stops.forEach((stop) => stop())
  }

  /** Read the clock again: "Today" and the overdue days follow the person's local day while the window is open. */
  tick(): void {
    const today = dayOf(this.#now())
    if (today === this.#today) return
    this.#today = today
    this.#normalize()
  }

  /** Show a list, smart or the person's own; on a stack, its todos. */
  choose(view: View): void {
    this.#view = view
    this.#column = 'todos'
    this.#selected = null
    this.draft = ''
    this.#failure = null
  }

  /** Open a todo's details; on a stack, they are the column shown. */
  open(todo: Todo): void {
    this.#selected = todo.id
    this.#column = 'detail'
  }

  /** On a stack: back from the details to the todos, from the todos to the Lists. */
  back(): void {
    this.#column = this.#column === 'detail' ? 'todos' : 'lists'
  }

  /**
   * Add what is typed as a todo. It goes in the list that is shown, or in the first list from a smart one, and it
   * takes what that smart list is about: due today from Today and Scheduled, flagged from Flagged. What was typed
   * stays when it could not be added.
   */
  async add(): Promise<void> {
    const list = this.target?.id
    if (!this.canAdd || list === undefined) return
    const title = this.draft.trim()
    const typed = this.draft
    const view = this.#view
    this.draft = ''
    const scheduled = view.kind === 'smart' && (view.id === 'today' || view.id === 'scheduled')
    const added = await this.#show(
      this.#rpc.add({
        list,
        title,
        ...(scheduled ? { due: dayOf(this.#now()) } : {}),
        ...(sameView(view, smart('flagged')) ? { flagged: true } : {})
      })
    )
    if (!added && this.draft === '') this.draft = typed
  }

  /** Tick a todo off, or bring a completed one back. */
  toggle(todo: Todo): Promise<boolean> {
    return this.#show(this.#rpc.toggle({ todo: todo.id }))
  }

  /** Give a todo another title: a blank one, a too-long one or the one it has changes nothing. */
  async rename(todo: Todo, title: string): Promise<boolean> {
    const next = title.trim()
    if (next === '' || checkTitle(next) !== null || next === todo.title) return false
    return this.#show(this.#rpc.update({ todo: todo.id, title: next }))
  }

  async annotate(todo: Todo, notes: string): Promise<boolean> {
    if (checkNotes(notes) !== null || notes === todo.notes) return false
    return this.#show(this.#rpc.update({ todo: todo.id, notes }))
  }

  setFlag(todo: Todo, flagged: boolean): Promise<boolean> {
    return this.#show(this.#rpc.update({ todo: todo.id, flagged }))
  }

  /** Open the Due sheet on a todo's day. */
  openDue(todo: Todo): void {
    this.dueDraft = { todo: todo.id, value: todo.due }
  }
  cancelDue(): void {
    this.dueDraft = null
  }
  /** Keep the day chosen in the Due sheet. The sheet stays open when the change failed. */
  async saveDue(): Promise<void> {
    const draft = this.dueDraft
    if (!draft) return
    const todo = this.#live.find((t) => t.id === draft.todo)
    if (!todo || draft.value === todo.due) {
      this.dueDraft = null
      return
    }
    if (await this.#show(this.#rpc.update({ todo: todo.id, due: draft.value }))) this.dueDraft = null
  }

  /** Delete a todo at once and offer Undo (decision 005); the details close. */
  remove(todo: Todo): void {
    void this.flush()
    this.#pending = todo
    this.#selected = null
    if (this.#column === 'detail') this.#column = 'todos'
    this.announcement = `Deleted “${todo.title}”. Undo available.`
    this.#held = false
    this.#arm(this.#undoMs)
  }

  /** Put the deleted todo back where it was. */
  undo(): void {
    const pending = this.#pending
    if (!pending) return
    this.#drop()
    this.announcement = `Restored “${pending.title}”.`
  }

  /** Keep the Undo offer while the pointer or the keyboard focus is on it; it runs on again when they leave. */
  hold(held: boolean): void {
    if (!this.#pending || held === this.#held) return
    this.#held = held
    if (held) clearTimeout(this.#timer)
    // a moment more after the pointer or focus leaves, so it does not vanish as it is let go
    else this.#arm(Math.max(this.#deadline - Date.now(), Math.min(2000, this.#undoMs)))
  }

  /** Tell the backend about the delete Undo is offered for, now: the offer ends. */
  async flush(): Promise<void> {
    const pending = this.#pending
    if (!pending) return
    this.#drop()
    // a refusal is the banner (and the bridge records the rejected call): the todo is back in its list
    await this.#show(this.#rpc.remove({ todo: pending.id }))
  }

  #arm(ms: number): void {
    clearTimeout(this.#timer)
    this.#deadline = Date.now() + ms
    this.#timer = setTimeout(() => void this.flush(), ms)
  }
  #drop(): void {
    clearTimeout(this.#timer)
    this.#pending = null
    this.#held = false
  }

  /** Open the New List sheet, offering the next colour. */
  openListForm(): void {
    this.listForm = { name: '', color: this.nextColor }
  }
  closeListForm(): void {
    this.listForm = null
  }

  /** Add the list in the sheet and show it. The sheet and what was typed stay when it could not be added. */
  async commitList(): Promise<void> {
    const form = this.listForm
    if (!form || !this.listFormCanSave) return
    const before = new Set(this.#board.lists.map((l) => l.id))
    if (!(await this.#show(this.#rpc.addList({ name: form.name.trim(), color: form.color })))) return
    this.listForm = null
    const added = this.#board.lists.find((l) => !before.has(l.id))
    if (added) this.choose(listView(added.id))
  }

  /** Ask before the list that is shown is deleted. */
  askDeleteList(): void {
    if (this.list && this.canDeleteList) this.deleting = this.list.id
  }

  /** Delete the list asked about and its todos; the window shows All, in every layout. */
  async confirmDeleteList(): Promise<void> {
    const id = this.deleting
    this.deleting = null
    if (id === null) return
    if (await this.#show(this.#rpc.removeList({ list: id }))) {
      this.#view = smart('all')
      this.#selected = null
      this.#column = 'todos'
    }
  }
}
