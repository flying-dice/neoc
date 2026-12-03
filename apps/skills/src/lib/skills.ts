import {
  LIMITS,
  SKILL_MD,
  checkName,
  checkPath,
  fileOf,
  newSkillText,
  sortedSkills,
  tagCounts,
  tagsOf
} from './skill'

type Skill = VosApp.Skills.Skill
type SkillFile = VosApp.Skills.SkillFile

/** What the window needs of the backend: the skills and the ways of changing them (`main.ts` sends them on the bus). */
export interface SkillsRpc {
  skills(): Promise<Skill[]>
  addSkill(params: VosApp.Skills.AddSkillParams): Promise<Skill[]>
  updateSkill(params: VosApp.Skills.UpdateSkillParams): Promise<Skill[]>
  removeSkill(params: VosApp.Skills.RemoveSkillParams): Promise<Skill[]>
}
/** Where the window hears that the host connection came back (`host:reconnected`): what changed while it was away reached nobody. */
export interface SkillsEvents {
  on(name: 'host:reconnected', fn: () => void): () => void
}

/** Which column a narrow window shows (decision 005: one column below 700 points). */
export type Column = 'library' | 'list' | 'detail'
export type Tab = 'preview' | 'source'
export type SheetKind = 'new-skill' | 'rename-skill' | 'new-file' | 'rename-file'

/** A form sheet for a name or a path: adding or renaming a skill or a file. */
export interface SheetForm {
  kind: SheetKind
  name: string
  description: string
  path: string
  /** The name or path being renamed. */
  original: string
}

/** The editor's draft of one file, kept until it is saved or discarded (decision 006: each file is saved on its own). */
export interface EditorDraft {
  skill: string
  path: string
  original: string
  text: string
  preview: boolean
}

export type Confirm = { kind: 'delete-skill'; name: string } | { kind: 'delete-file'; path: string }

/** A change refused outside a sheet or the editor (a delete), to be told in an alert. */
export interface Notice {
  title: string
  message: string
}

const messageOf = (e: unknown): string => (e instanceof Error ? e.message : String(e))
const NO_SKILL = 'There is no such skill.'
const NO_FILE = 'This file was renamed or removed elsewhere, so it can’t be saved. Copy your text, then discard.'

/**
 * One window's Skills (designs/002-skills-window.md): the skills, where the person is among them (the library, the
 * search, the open skill and file, the column a narrow window shows), and the editor, sheet and question on top. The
 * skills are the backend's: every change is a call that answers with all of them, and this holds the last answer.
 */
export class Skills {
  // the list is replaced whole by each answer, never edited in place
  #skills: Skill[] = []
  #loaded = false
  #loadFailure: string | null = null
  #library: string | null = null
  #query = ''
  #selected: string | null = null
  #file: string | null = null
  #column: Column = 'library'
  #tab: Tab = 'preview'
  #editor: EditorDraft | null = null
  #discarding = false
  #banner: string | null = null
  #sheet: SheetForm | null = null
  #sheetFailure: string | null = null
  #confirm: Confirm | null = null
  #notice: Notice | null = null
  #busy = false
  readonly #observers = new Set<() => void>()
  #pending = false

  /**
   * Be told when anything here changes (the view controllers read what they show from this object, as a Swift view
   * controller observes its store's change notification). Changes made together are told once, after them. Returns a
   * function that stops it.
   */
  observe(observer: () => void): () => void {
    this.#observers.add(observer)
    return () => this.#observers.delete(observer)
  }
  #changed(): void {
    if (this.#pending) return
    this.#pending = true
    queueMicrotask(() => {
      this.#pending = false
      for (const observer of [...this.#observers]) observer()
    })
  }
  /** Why the first load failed, in the backend's words. */
  get loadFailure(): string | null {
    return this.#loadFailure
  }
  /** The chosen tag, or null for All Skills. */
  get library(): string | null {
    return this.#library
  }
  get query(): string {
    return this.#query
  }
  set query(query: string) {
    this.#query = query
    this.#changed()
  }
  /** Which column a narrow window shows. */
  get column(): Column {
    return this.#column
  }
  set column(column: Column) {
    this.#column = column
    this.#changed()
  }
  get tab(): Tab {
    return this.#tab
  }
  set tab(tab: Tab) {
    this.#tab = tab
    this.#changed()
  }
  get editor(): EditorDraft | null {
    return this.#editor
  }
  /** Cancel was asked for with changes in the editor: Discard Changes or Keep Editing. */
  get discarding(): boolean {
    return this.#discarding
  }
  set discarding(discarding: boolean) {
    this.#discarding = discarding
    this.#changed()
  }
  /** Why the editor's last save was refused; it clears when the text changes. */
  get banner(): string | null {
    return this.#banner
  }
  get sheet(): SheetForm | null {
    return this.#sheet
  }
  /** Why the sheet's last change was refused by the backend; it clears when the sheet is typed in. */
  get sheetFailure(): string | null {
    return this.#sheetFailure
  }
  get confirm(): Confirm | null {
    return this.#confirm
  }
  set confirm(confirm: Confirm | null) {
    this.#confirm = confirm
    this.#changed()
  }
  get notice(): Notice | null {
    return this.#notice
  }
  set notice(notice: Notice | null) {
    this.#notice = notice
    this.#changed()
  }
  /** A change is on its way: nothing is sent twice. */
  get busy(): boolean {
    return this.#busy
  }

  readonly #rpc: SkillsRpc
  readonly #events: SkillsEvents

  constructor(rpc: SkillsRpc, events: SkillsEvents) {
    this.#rpc = rpc
    this.#events = events
  }

  get skills(): readonly Skill[] {
    return this.#skills
  }
  get loaded(): boolean {
    return this.#loaded
  }
  /** Every tag in use, by name, with how many skills carry it. */
  get tags(): { tag: string; count: number }[] {
    return tagCounts(this.#skills)
  }
  /** The skills the list shows: in the library, matching the search, by name. */
  get visible(): Skill[] {
    const q = this.query.trim().toLowerCase()
    return sortedSkills(this.#skills).filter(
      (s) => this.#inLibrary(s) && (q === '' || s.name.toLowerCase().includes(q) || s.description.toLowerCase().includes(q))
    )
  }
  /** The list's title: the chosen library. */
  get title(): string {
    return this.library ?? 'All Skills'
  }
  /** How many skills a library holds (null: All Skills). */
  count(library: string | null): number {
    return library === null ? this.#skills.length : this.#skills.filter((s) => tagsOf(s.text).includes(library)).length
  }
  /** The open skill. */
  get skill(): Skill | null {
    return this.#skills.find((s) => s.id === this.#selected) ?? null
  }
  /** The open file of the open skill (its SKILL.md unless another was chosen). */
  get file(): SkillFile | null {
    const skill = this.skill
    return skill ? (fileOf(skill, this.#file ?? SKILL_MD) ?? null) : null
  }

  #inLibrary(s: Skill): boolean {
    return this.library === null || tagsOf(s.text).includes(this.library)
  }

  /** Take a new answer: a tag nobody carries is left for All Skills, and a skill or file that went is closed. */
  #take(skills: Skill[]): void {
    this.#changed()
    this.#skills = skills
    this.#loaded = true
    this.#loadFailure = null
    if (this.library !== null && this.count(this.library) === 0) this.#library = null
    const skill = this.skill
    if (!skill) {
      this.#selected = null
      this.#file = null
      if (this.column === 'detail') this.#column = 'list'
    } else if (!fileOf(skill, this.#file ?? SKILL_MD)) this.#file = SKILL_MD
  }

  /** Read the skills. A failure before the first answer is kept, to be shown with Try Again. */
  async load(): Promise<void> {
    try {
      this.#take(await this.#rpc.skills())
    } catch (e) {
      if (!this.#loaded) this.#loadFailure = messageOf(e)
      this.#changed()
    }
  }

  /** Read the skills again when the host connection comes back. Returns a function that stops listening. */
  listen(): () => void {
    return this.#events.on('host:reconnected', () => void this.load())
  }

  /** Choose All Skills (null) or a tag. The open skill stays open only while the list shows it (NAV-02). */
  chooseLibrary(library: string | null): void {
    this.#changed()
    this.#library = library
    this.#column = 'list'
    const skill = this.skill
    if (skill && !this.#inLibrary(skill)) {
      this.#selected = null
      this.#file = null
    }
  }

  /** Open a skill, on its SKILL.md and Preview. */
  choose(id: string): void {
    this.#changed()
    this.#selected = id
    this.#file = SKILL_MD
    this.#tab = 'preview'
    this.#column = 'detail'
  }

  /** Open a file of the open skill (SKILL.md is the way back to the skill). */
  open(path: string): void {
    this.#changed()
    this.#file = path
    this.#tab = 'preview'
    this.#column = 'detail'
  }

  /** Back, in a narrow window: from a file to its skill, from the skill to the list, from the list to the Library. */
  back(): void {
    this.#changed()
    if (this.column === 'detail' && this.#file !== null && this.#file !== SKILL_MD) this.#file = SKILL_MD
    else if (this.column === 'detail') this.#column = 'list'
    else this.#column = 'library'
  }

  // the editor

  /** Edit the open file in the full-window editor. */
  startEdit(): void {
    this.#changed()
    const skill = this.skill
    const file = this.file
    if (!skill || !file) return
    this.#editor = { skill: skill.id, path: file.path, original: file.text, text: file.text, preview: false }
    this.#banner = null
    this.#discarding = false
  }

  /** Type into the editor: a refusal shown for the last save goes. */
  type(text: string): void {
    this.#changed()
    if (!this.editor) return
    this.editor.text = text
    this.#banner = null
  }

  /** Write or Preview, in the editor of a Markdown file. */
  setPreview(preview: boolean): void {
    if (!this.#editor) return
    this.#editor.preview = preview
    this.#changed()
  }

  get dirty(): boolean {
    return this.editor !== null && this.editor.text !== this.editor.original
  }
  get overLimit(): boolean {
    return this.editor !== null && this.editor.text.length > LIMITS.text
  }
  /** Save is there for a change that the backend would keep: not over the limit, and not a blank SKILL.md. */
  get canSave(): boolean {
    const e = this.editor
    return e !== null && this.dirty && !this.overLimit && (e.path !== SKILL_MD || e.text.trim() !== '') && !this.busy
  }
  /** The editor's footer: counts, or why Save is not there. */
  get footer(): string {
    const e = this.editor
    if (!e) return ''
    const chars = `${e.text.length.toLocaleString('en')} of ${LIMITS.text.toLocaleString('en')} characters`
    if (this.overLimit) return `${chars}. Shorten this file to save it.`
    if (e.path === SKILL_MD && this.dirty && e.text.trim() === '') return 'SKILL.md can’t be blank.'
    const lines = e.text === '' ? 1 : e.text.split('\n').length
    return `${lines} ${lines === 1 ? 'line' : 'lines'} · ${chars}`
  }

  /** Save the file being edited, and only it, into the skill as the backend has it now. */
  async saveEditor(): Promise<boolean> {
    try {
      return await this.#saveEditor()
    } finally {
      this.#changed()
    }
  }
  async #saveEditor(): Promise<boolean> {
    this.#changed()
    const e = this.editor
    if (!e || !this.canSave) return false
    const refused = await this.#change(e.skill, (skill) => {
      if (e.path === SKILL_MD) return { text: e.text }
      if (!skill.files.some((f) => f.path === e.path)) return NO_FILE
      return { files: skill.files.map((f) => (f.path === e.path ? { path: f.path, text: e.text } : f)) }
    })
    if (refused !== null) {
      if (this.editor === e) this.#banner = refused
      return false
    }
    if (this.editor === e) this.closeEditor()
    return true
  }

  /** Cancel or Escape: leave at once, or with changes, ask first. */
  cancelEditor(): void {
    this.#changed()
    if (this.dirty) this.#discarding = true
    else this.closeEditor()
  }

  /** Leave the editor, keeping nothing of the draft. */
  closeEditor(): void {
    this.#changed()
    this.#editor = null
    this.#banner = null
    this.#discarding = false
  }

  // sheets for names and paths

  /** Open a sheet: a new skill, or a new file of the open skill, or a rename with the current value filled in. */
  openSheet(kind: SheetKind): void {
    this.#changed()
    const name = kind === 'rename-skill' ? (this.skill?.name ?? '') : ''
    const path = kind === 'rename-file' ? (this.file?.path ?? '') : ''
    if ((kind === 'new-file' || kind === 'rename-skill') && !this.skill) return
    if (kind === 'rename-file' && (path === '' || path === SKILL_MD)) return
    this.#sheet = { kind, name, description: '', path, original: name || path }
    this.#sheetFailure = null
  }

  closeSheet(): void {
    this.#changed()
    this.#sheet = null
    this.#sheetFailure = null
  }

  /** The sheet's problem, in one sentence: the rule a value breaks, else what the backend said. */
  get sheetError(): string | null {
    const f = this.sheet
    if (!f) return null
    const names = this.#skills.map((s) => s.name)
    const paths = this.skill?.files.map((x) => x.path) ?? []
    switch (f.kind) {
      case 'new-skill':
        return f.description.length > LIMITS.description
          ? `Use ${LIMITS.description.toLocaleString('en')} characters or fewer for the description.`
          : (checkName(f.name, names) ?? this.sheetFailure)
      case 'rename-skill':
        return checkName(
          f.name,
          names.filter((n) => n !== f.original)
        ) ?? this.sheetFailure
      case 'new-file':
        return checkPath(f.path, paths) ?? this.sheetFailure
      case 'rename-file':
        return checkPath(
          f.path,
          paths.filter((p) => p !== f.original)
        ) ?? this.sheetFailure
    }
  }

  /** Whether the sheet's button is there: its field filled in, and nothing wrong with it. */
  get sheetCanSave(): boolean {
    const f = this.sheet
    if (!f || this.busy) return false
    const value = f.kind === 'new-skill' || f.kind === 'rename-skill' ? f.name : f.path
    return value.trim() !== '' && this.sheetError === null
  }

  /** A field of the sheet was typed in. */
  setSheetField(field: 'name' | 'description' | 'path', value: string): void {
    if (!this.#sheet) return
    this.#sheet[field] = value
    this.edited()
  }

  /** Something was typed in the sheet: what the backend said of the last value goes. */
  edited(): void {
    this.#changed()
    this.#sheetFailure = null
  }

  /** Add or rename. A new skill is selected and shown; a new file opens in the editor. */
  async commitSheet(): Promise<boolean> {
    try {
      return await this.#commitSheet()
    } finally {
      this.#changed()
    }
  }
  async #commitSheet(): Promise<boolean> {
    this.#changed()
    const f = this.sheet
    if (!f || !this.sheetCanSave) return false
    const name = f.name.trim()
    const path = f.path.trim()
    let refused: string | null
    switch (f.kind) {
      case 'new-skill':
        refused = await this.#call(() => this.#rpc.addSkill({ name, text: newSkillText(name, f.description), files: [] }))
        if (refused === null) {
          // a search or tag that would hide it is cleared, so the new skill is shown
          this.#query = ''
          this.#library = null
          const added = this.#skills.find((s) => s.name === name)
          if (added) this.choose(added.id)
        }
        break
      case 'rename-skill':
        refused = await this.#change(this.#selected, (skill) => ({
          name,
          text: skill.text.replace(`\nname: ${f.original}\n`, `\nname: ${name}\n`)
        }))
        break
      case 'new-file':
        refused = await this.#change(this.#selected, (skill) => ({ files: [...skill.files, { path, text: '' }] }))
        if (refused === null && this.sheet === f) {
          this.closeSheet()
          this.open(path)
          this.startEdit()
          return true
        }
        break
      case 'rename-file':
        refused = await this.#change(this.#selected, (skill) =>
          skill.files.some((x) => x.path === f.original)
            ? { files: skill.files.map((x) => (x.path === f.original ? { path, text: x.text } : x)) }
            : 'There is no such file.'
        )
        if (refused === null) this.#file = path
        break
    }
    if (refused !== null) {
      if (this.sheet === f) this.#sheetFailure = refused
      return false
    }
    if (this.sheet === f) this.closeSheet()
    return true
  }

  // deleting

  askDeleteSkill(): void {
    this.#changed()
    if (this.skill) this.#confirm = { kind: 'delete-skill', name: this.skill.name }
  }
  askDeleteFile(): void {
    this.#changed()
    const path = this.file?.path
    if (path && path !== SKILL_MD) this.#confirm = { kind: 'delete-file', path }
  }

  /** The answer to the question was Delete. */
  async confirmDelete(): Promise<boolean> {
    try {
      return await this.#confirmDelete()
    } finally {
      this.#changed()
    }
  }
  async #confirmDelete(): Promise<boolean> {
    this.#changed()
    const c = this.confirm
    this.#confirm = null
    const skill = this.skill
    if (!c || !skill) return false
    if (c.kind === 'delete-skill') {
      const refused = await this.#call(() => this.#rpc.removeSkill({ skill: skill.id }))
      if (refused !== null) {
        this.#notice = { title: `“${c.name}” wasn’t deleted`, message: refused }
        return false
      }
      this.#selected = null
      this.#file = null
      this.#column = 'list'
      return true
    }
    const refused = await this.#change(skill.id, (s) => ({ files: s.files.filter((f) => f.path !== c.path) }))
    if (refused !== null) {
      this.#notice = { title: `“${c.path}” wasn’t deleted`, message: refused }
      return false
    }
    this.#file = SKILL_MD
    return true
  }

  // calls

  /** Make a call that answers with the skills; the reason when it is refused, else null. */
  async #call(call: () => Promise<Skill[]>): Promise<string | null> {
    if (this.busy) return 'Another change is still being saved.'
    this.#busy = true
    try {
      this.#take(await call())
      return null
    } catch (e) {
      return messageOf(e)
    } finally {
      this.#busy = false
      this.#changed()
    }
  }

  /**
   * Change one skill as the backend has it now, not as this window last saw it: a file saved here leaves a file another
   * window saved alone. `change` returns what to change, or why it cannot be. A skill removed elsewhere is not recreated.
   */
  async #change(id: string | null, change: (skill: Skill) => Partial<Pick<Skill, 'name' | 'text' | 'files'>> | string): Promise<string | null> {
    if (id === null) return NO_SKILL
    return this.#call(async () => {
      const now = (await this.#rpc.skills()).find((s) => s.id === id)
      if (!now) throw new Error(NO_SKILL)
      const changed = change(now)
      if (typeof changed === 'string') throw new Error(changed)
      return this.#rpc.updateSkill({ skill: id, name: changed.name ?? now.name, text: changed.text ?? now.text, files: changed.files ?? now.files })
    })
  }
}
