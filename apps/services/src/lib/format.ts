/**
 * What the window says of services, in words (decision 003): state words, the tile and dot colour that repeat them,
 * the filters and their counts, the list's summary, and how a setting the manager does not say is put.
 */
type Manager = VosApp.Services.Manager
type Restart = VosApp.Services.Restart
type Service = VosApp.Services.Service
type State = VosApp.Services.State
type Status = VosApp.Services.Status

/** What a person reads of a state: words, never colour alone. */
export const stateLabel = (state: State): string =>
  ({ running: 'Running', stopped: 'Stopped', failed: 'Failed', starting: 'Starting', stopping: 'Stopping', paused: 'Paused', unknown: 'Unknown' })[state]

/** The design's tile colours (the `--ios-*` tokens); each has a fill, a deeper dot tone and a glyph colour. */
export type Tone = 'green' | 'gray' | 'red' | 'orange' | 'indigo' | 'teal'
const TONES: Readonly<Record<State, Tone>> = { running: 'green', stopped: 'gray', unknown: 'gray', failed: 'red', starting: 'orange', stopping: 'orange', paused: 'indigo' }
export const toneOf = (state: State): Tone => TONES[state]
/** The Framework7 Icons glyph on a state's tile. */
const GLYPHS: Readonly<Record<State, string>> = {
  running: 'play_fill',
  stopped: 'stop_fill',
  failed: 'exclamationmark_triangle_fill',
  starting: 'ellipsis',
  stopping: 'ellipsis',
  paused: 'pause_fill',
  unknown: 'question'
}
export const glyphOf = (state: State): string => GLYPHS[state]

/** A service that is going: its first action stops it (starting, running and paused count as up). */
export const isUp = (service: Service): boolean => service.state === 'running' || service.state === 'starting' || service.state === 'paused'

export const RESTARTS: readonly Restart[] = ['never', 'on_failure', 'always']
export const restartLabel = (restart: Restart): string => ({ never: 'Never', on_failure: 'On Failure', always: 'Always' })[restart]

export type Filter = 'all' | 'running' | 'stopped' | 'failed' | 'autostart'
export interface FilterInfo {
  id: Filter
  label: string
  glyph: string
  tone: Tone
}
export const FILTERS: readonly FilterInfo[] = [
  { id: 'all', label: 'All Services', glyph: 'square_stack_3d_up_fill', tone: 'indigo' },
  { id: 'running', label: 'Running', glyph: 'play_fill', tone: 'green' },
  { id: 'stopped', label: 'Stopped', glyph: 'stop_fill', tone: 'gray' },
  { id: 'failed', label: 'Failed', glyph: 'exclamationmark_triangle_fill', tone: 'red' },
  { id: 'autostart', label: 'Start Automatically', glyph: 'power', tone: 'teal' }
]
export const filterLabel = (filter: Filter): string => FILTERS.find((f) => f.id === filter)?.label ?? ''

/** A service is in a filter. Running includes starting; Start Automatically only a reported true. */
export const matches = (service: Service, filter: Filter): boolean => {
  switch (filter) {
    case 'all':
      return true
    case 'running':
      return service.state === 'running' || service.state === 'starting'
    case 'stopped':
      return service.state === 'stopped'
    case 'failed':
      return service.state === 'failed'
    case 'autostart':
      return service.autostart === true
  }
}

/** The services whose name or description contains the words typed, whatever the capitals. */
export const search = (service: Service, text: string): boolean => {
  const needle = text.trim().toLowerCase()
  return needle === '' || service.label.toLowerCase().includes(needle) || (service.description ?? '').toLowerCase().includes(needle)
}

const collator = new Intl.Collator('en', { numeric: true, sensitivity: 'base' })
/** By name, as a person sorts them: `svc2` before `svc10`. */
export const byName = (a: Service, b: Service): number => collator.compare(a.label, b.label)

/** The list's summary: `4 running of 10`, or a plain count for a state filter. */
export function summary(visible: readonly Service[], filter: Filter): string {
  if (visible.length === 0) return 'No services'
  if (filter === 'running' || filter === 'stopped' || filter === 'failed') return `${visible.length} service${visible.length === 1 ? '' : 's'}`
  const up = visible.filter((s) => matches(s, 'running')).length
  return `${up} running of ${visible.length}`
}

/** What an empty filter says, when nothing was searched. */
export const emptyFilterMessage = (filter: Filter): string =>
  ({
    all: 'There are no services.',
    running: 'No service is running right now.',
    stopped: 'No service is stopped right now.',
    failed: 'No service has failed.',
    autostart: 'No service starts automatically.'
  })[filter]

/** The line under a row's description: the manager's own words about the state, and whether it starts by itself. */
export const metaOf = (service: Service): string =>
  [service.stateDetail ?? '', service.autostart === true ? 'Starts automatically' : ''].filter((part) => part !== '').join(' · ')

/** A banner's title, by how the change ended. */
export const statusTitle = (status: Exclude<Status, 'done'>): string =>
  ({ denied: 'Not Allowed', failed: 'Didn’t Work', unsupported: 'Not Supported', invalid: 'Check the Details', missing: 'Service Not Found' })[status]

/** What the backend adds when a change of several steps stopped part-way (server/manager.luau). */
export const PARTIAL = 'Part of the change may already have been made; the details show what the machine has now.'
/** A refusal's sentence, and whether it says part of the change may have been made (shown as its own line). */
export function splitPartial(message: string): { message: string; partial: boolean } {
  const at = message.indexOf(PARTIAL)
  return at < 0 ? { message, partial: false } : { message: message.slice(0, at).trim(), partial: true }
}

/**
 * How a setting is said when it has no value to show (decision 007): a manager that has no word for it is
 * "Not Supported"; one that has, and did not say it for this service, is "Not Available". `null` when there is a value.
 */
export function unsaid(manager: Manager, field: string, present: boolean): string | null {
  if (!manager.reported.includes(field)) return 'Not Supported'
  return present ? null : 'Not Available'
}

/** Text cut in two so its ending always shows (a name or a path cut in the middle). */
export function middleCut(text: string, tail = 12): { head: string; tail: string } {
  return text.length <= tail * 2 ? { head: text, tail: '' } : { head: text.slice(0, -tail), tail: text.slice(-tail) }
}

/**
 * Text cut after each `/`, so a path can break there (a `<wbr>` between the parts) before it has to break inside a
 * word, as the design's text does. The parts joined are the text.
 */
export const breakable = (text: string): string[] => text.split(/(?<=\/)/)

/** A count in words: `1 service`, `3 services`. */
export const services = (n: number): string => `${n} service${n === 1 ? '' : 's'}`
