/**
 * The New Service form, as typed: the rules a registration is judged by before anything is sent (story 007), the
 * first problem only, with the field it is about, and the sentence that says how to put it right.
 */
type Restart = VosApp.Services.Restart

export const LIMITS = { label: 200, program: 4000, description: 1000, delay: 86_400 } as const

/** A service as it is typed, before it is registered. */
export interface Draft {
  label: string
  program: string
  /** One argument a line. */
  args: string
  description: string
  workingDirectory: string
  /** One `NAME=value` a line. */
  environment: string
  autostart: boolean
  restart: Restart
  /** Seconds, as typed; empty for none. */
  restartDelay: string
}
export const NO_DRAFT: Readonly<Draft> = {
  label: '',
  program: '',
  args: '',
  description: '',
  workingDirectory: '',
  environment: '',
  autostart: false,
  restart: 'never',
  restartDelay: ''
}

/** The fields of the form a problem can be about. */
export type Field = 'label' | 'program' | 'args' | 'description' | 'workingDirectory' | 'environment' | 'restartDelay'
export interface Problem {
  field: Field
  message: string
}

/** A full path: `/…` or a Windows drive (`C:\…`). */
export const isAbsolute = (path: string): boolean => path.startsWith('/') || /^[A-Za-z]:[\\/]/.test(path)

const lines = (text: string): string[] =>
  text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '')

/** The arguments typed, one a line, blank lines dropped. */
export const argsOf = (draft: Draft): string[] => lines(draft.args)

/** The variables typed, one `NAME=value` a line (the value may hold `=`). */
export function variablesOf(draft: Draft): { name: string; value: string }[] {
  return lines(draft.environment).map((line) => {
    const at = line.indexOf('=')
    return { name: line.slice(0, at), value: line.slice(at + 1) }
  })
}

/**
 * Every problem of what is typed, in the order of the form; the first is the one that is said. A blank field is not a
 * problem (a blank name or program only keeps Register off). An option the manager does not keep is not judged.
 */
export function problems(draft: Draft, taken: readonly string[], keeps: (option: string) => boolean): Problem[] {
  const found: Problem[] = []
  const label = draft.label.trim()
  if (label.length > LIMITS.label) found.push({ field: 'label', message: `Use ${LIMITS.label} characters or fewer.` })
  else if (label !== '' && !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(label))
    found.push({ field: 'label', message: 'Start with a letter or digit, then use letters, digits, “.”, “_” or “-”, like report-mailer.' })
  else if (taken.includes(label)) found.push({ field: 'label', message: `A service called “${label}” is there already.` })
  const program = draft.program.trim()
  if (program !== '' && !isAbsolute(program)) found.push({ field: 'program', message: 'Use the full path of the program, like /usr/local/bin/sync.' })
  else if (program.length > LIMITS.program) found.push({ field: 'program', message: `Use ${LIMITS.program} characters or fewer.` })
  if (keeps('description') && draft.description.length > LIMITS.description)
    found.push({ field: 'description', message: `Use ${LIMITS.description} characters or fewer.` })
  const directory = draft.workingDirectory.trim()
  if (keeps('working_directory') && directory !== '' && !isAbsolute(directory))
    found.push({ field: 'workingDirectory', message: 'Use the full path of a folder, like /var/lib/sync.' })
  if (keeps('environment') && lines(draft.environment).some((line) => line.indexOf('=') < 1))
    found.push({ field: 'environment', message: 'Write each variable as NAME=value, one per line.' })
  const delay = draft.restartDelay.trim()
  if (keeps('restart_delay_secs') && delay !== '' && (!/^\d{1,5}$/.test(delay) || Number(delay) > LIMITS.delay))
    found.push({ field: 'restartDelay', message: 'Use a whole number of seconds from 0 to 86,400.' })
  return found
}

/** Something is typed: leaving the form would lose it. */
export const isDirty = (draft: Draft): boolean => (Object.keys(NO_DRAFT) as (keyof Draft)[]).some((key) => draft[key] !== NO_DRAFT[key])

const OPTIONS: Readonly<Record<string, Field>> = {
  program: 'program',
  args: 'args',
  description: 'description',
  working_directory: 'workingDirectory',
  environment: 'environment',
  restart_delay_secs: 'restartDelay'
}
/** The field of the form that a refusal of the service manager is about, when its sentence names it. */
export function fieldOf(message: string): Field | undefined {
  if (/^label "/.test(message) || /is there already\.?$/.test(message)) return 'label'
  const option = /option "([a-z_]+)"/.exec(message)?.[1]
  return option === undefined ? undefined : OPTIONS[option]
}
