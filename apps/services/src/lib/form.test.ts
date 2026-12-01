import { describe, expect, test } from 'bun:test'
import { fieldOf, isAbsolute, isDirty, NO_DRAFT, problems, type Draft } from './form'

const all = (): boolean => true
const draft = (change: Partial<Draft>): Draft => ({ ...NO_DRAFT, ...change })
const first = (change: Partial<Draft>, taken: string[] = [], keeps: (o: string) => boolean = all) => problems(draft(change), taken, keeps)[0]

describe('the New Service form’s rules (story 007)', () => {
  test('blank is not a problem: it only keeps Register off', () => {
    expect(problems(NO_DRAFT, [], all)).toEqual([])
  })

  test('a name: letters, digits, “.”, “_” or “-”, starting with a letter or digit; 200 at most; not taken', () => {
    expect(first({ label: 'a/../x' })?.field).toBe('label')
    expect(first({ label: '-x' })?.field).toBe('label')
    expect(first({ label: 'a b' })?.field).toBe('label')
    expect(first({ label: 'my.svc_1-x' })).toBeUndefined()
    expect(first({ label: 'a'.repeat(200) })).toBeUndefined()
    expect(first({ label: 'a'.repeat(201) })).toEqual({ field: 'label', message: 'Use 200 characters or fewer.' })
    expect(first({ label: 'nginx' }, ['nginx'])?.message).toBe('A service called “nginx” is there already.')
  })

  test('a program is a full path (Windows too), 4000 at most', () => {
    expect(first({ program: 'bin/x' })?.field).toBe('program')
    expect(first({ program: 'C:\\Tools\\x.exe' })).toBeUndefined()
    expect(first({ program: '/' + 'a'.repeat(4000) })?.field).toBe('program')
    expect(isAbsolute('/x') && isAbsolute('D:/x') && !isAbsolute('x')).toBe(true)
  })

  test('description 1000 at most; working directory a full path; variables NAME=value; delay 0 to 86,400', () => {
    expect(first({ description: 'd'.repeat(1001) })?.field).toBe('description')
    expect(first({ workingDirectory: 'var/lib' })?.message).toBe('Use the full path of a folder, like /var/lib/sync.')
    expect(first({ environment: 'TZ=UTC\nbad' })?.field).toBe('environment')
    expect(first({ environment: '=v' })?.field).toBe('environment')
    expect(first({ environment: 'A=b=c' })).toBeUndefined()
    for (const ok of ['0', '86400']) expect(first({ restartDelay: ok })).toBeUndefined()
    for (const bad of ['86401', '-1', '123456', '1.5']) expect(first({ restartDelay: bad })?.message).toBe('Use a whole number of seconds from 0 to 86,400.')
  })

  test('only the first problem is said, in the order of the form', () => {
    expect(first({ label: 'nginx', program: 'bin/x', restartDelay: 'x' }, ['nginx'])?.field).toBe('label')
  })

  test('an option the manager does not keep is not judged', () => {
    expect(first({ restartDelay: 'bad' }, [], (o) => o !== 'restart_delay_secs')).toBeUndefined()
  })

  test('something typed, or a setting moved, is unsaved', () => {
    expect(isDirty(NO_DRAFT)).toBe(false)
    expect(isDirty(draft({ autostart: true }))).toBe(true)
    expect(isDirty(draft({ restart: 'always' }))).toBe(true)
  })

  test('the field a refusal of the manager is about is read from its sentence', () => {
    expect(fieldOf('A service called nginx is there already.')).toBe('label')
    expect(fieldOf('option "program" must be an absolute path, not "x"')).toBe('program')
    expect(fieldOf('option "working_directory" is not a folder')).toBe('workingDirectory')
    expect(fieldOf('something else')).toBeUndefined()
  })
})
