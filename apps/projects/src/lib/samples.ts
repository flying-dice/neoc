/**
 * A workspace with something in every part of it, for the stories: two projects, a board with issues in each column,
 * and pages with pages under them. The issues name people and agents: one is assigned to an agent, one to a person who is
 * no longer active, and one was raised by an agent that was removed since.
 */
type Project = VosApp.Projects.Project
import { ADA, BUILDER, GONE, GRACE, LINUS, MEMBERS, WEBSITE, createFakeBackend, issue, page, type FakeBackend } from './fakeApi'
import { lookUp, type Who } from '@vos/kit/members'
import { assignable } from './members'

export const APP: Project = { id: 2, key: 'APP', name: 'Mobile App', color: 'purple' }

export const ISSUES = [
  issue(1, 'Write the home page', { type: 'story', reporter: ADA.id, assignee: GRACE.id, updated_by: ADA.id }),
  issue(2, 'Fix the footer links', {
    type: 'bug',
    priority: 'high',
    description: 'They go nowhere on the pricing page.',
    reporter: GRACE.id,
    assignee: BUILDER.id,
    updated_by: BUILDER.id
  }),
  issue(3, 'Pick the colours', { status: 'doing', reporter: GONE, assignee: LINUS.id, updated_by: ADA.id }),
  issue(4, 'Compress the images', { priority: 'low' }),
  issue(5, 'Register the domain', { status: 'done', reporter: BUILDER.id, updated_by: BUILDER.id }),
  issue(6, 'Sketch the tab bar', { project: 2, key: 'APP-1' })
]

export const PAGES = [
  page(1, 'Design'),
  page(2, 'Colours', { parent: 1 }),
  page(3, 'Type', { parent: 1 }),
  page(4, 'Launch plan'),
  page(5, 'Roadmap', { project: 2 })
]

export const BODIES = {
  1: 'How the site should look and read.\n\nCalm, plain, and quick to load. Every page says one thing.',
  2: 'Blue for what can be pressed. Gray for what is beside the point.'
}

/** The sample members as an issue shows them, by id, for a story of a part that is handed them. */
export const who = (id: string | undefined): Who | undefined => lookUp(new Map(MEMBERS.map((m) => [m.id, m])), id)
/** Who a sample issue can be assigned to. */
export const ASSIGNABLE = assignable(MEMBERS)

/** A backend that starts with the sample workspace. */
export const sample = (): FakeBackend =>
  createFakeBackend({ projects: [WEBSITE, APP], issues: ISSUES, pages: PAGES, bodies: BODIES, members: MEMBERS, me: ADA.id })
