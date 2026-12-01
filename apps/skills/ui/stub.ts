// The host's bridge for the headless UI checks: the globals `RPC` and `vos` over the fake backend, with the design's seven skills (`?state=empty|loadfail`, `?theme=dark`).
import { createFailingBackend, createFakeBackend } from '../src/lib/fakeApi'

type Skill = VosApp.Skills.Skill
const quick = (name: string, desc: string, version: string, tags: string): Skill => ({
  id: name,
  name,
  description: desc,
  text: `---\nname: ${name}\ndescription: ${desc}\nversion: ${version}\ntags: [${tags}]\n---\n# ${name}\nFollow the steps in order.\n\n- Read the input\n- Do the work\n- Report back`,
  files: []
})
const many: Skill[] = [
  {
    id: 'code-review',
    name: 'code-review',
    description: 'Review a change for correctness bugs and unclear names',
    text: '---\nname: code-review\ndescription: Review a change for correctness bugs and unclear names\nversion: 1.4.0\ntags: [engineering, review]\n---\n# Code review\nRead the **diff** first, then the tests.\n\n## Check\n- Does it handle the empty case?\n- Are errors explicit?\n- Is each name honest?\n\nReport findings with `file:line`.',
    files: [{ path: 'checklist.md', text: '# Checklist\n- Empty input\n- Large input\n- Concurrent callers' }]
  },
  {
    id: 'release-notes',
    name: 'release-notes',
    description: 'Draft release notes from the merged changes since the last tag',
    text: '---\nname: release-notes\ndescription: >\n  Draft release notes from the\n  merged changes since the last tag\nversion: 0.9.2\ntags: [writing, engineering]\n---\n# Release notes\nGroup changes by area, newest first.\n\n## Steps\n- Run `scripts/changes.sh`\n- Group by area\n- Fill in `template.md`\n\n```\nscripts/changes.sh > changes.txt\n```\n\nKeep each entry to one line.',
    files: [
      { path: 'scripts/changes.sh', text: '#!/bin/sh\n# List merged changes since the last tag\ngit log --oneline "$(git describe --tags --abbrev=0)"..HEAD' },
      { path: 'template.md', text: '# {{version}}\n\n## Added\n\n## Fixed\n' }
    ]
  },
  quick('brand-voice', 'Rewrite copy in the company voice: plain, warm, specific', '0.3.0', 'writing, brand'),
  quick('sql-reviewer', 'Check SQL for correctness, performance and injection risks', '2.0.1', 'data, review'),
  quick('meeting-summary', 'Turn a transcript or notes into decisions, actions and open questions', '1.1.0', 'writing, productivity'),
  quick('incident-postmortem', 'Structure a blameless postmortem with timeline, impact and root cause', '0.1.0', 'operations'),
  quick('api-docs', 'Generate reference documentation from an OpenAPI file or source code', '1.0.0', 'engineering, docs')
]

const params = new URLSearchParams(location.search)
/** Skills whose content stresses width (`?state=wide`): every kind of long thing a skill can hold. */
const LONG_WORD = 'supercalifragilisticexpialidocious'.repeat(6)
const LONG_URL = `https://example.com/a/very/long/path/${'segment-'.repeat(30)}end?query=${'x'.repeat(80)}`
const wide: Skill[] = [
  {
    id: 'wide',
    name: `wide-${'n'.repeat(56)}`,
    description: `A description with ${LONG_WORD} in it`,
    text: [
      '---',
      `name: wide`,
      `description: A description with ${LONG_WORD} in it`,
      'version: 1.0.0',
      `tags: [${'longtag'.repeat(12)}, short]`,
      `homepage: ${LONG_URL}`,
      '---',
      `# Heading ${LONG_WORD}`,
      `A paragraph with ${LONG_WORD} and a link ${LONG_URL} and \`${LONG_WORD}\` inline.`,
      '',
      '```',
      `const line = '${'x'.repeat(300)}'`,
      '```',
      '',
      '| Column one | Column two | Column three | Column four | Column five | Column six |',
      '| --- | --- | --- | --- | --- | --- |',
      `| ${LONG_WORD} | b | c | d | e | f |`,
      '',
      `- A bullet with ${LONG_URL}`
    ].join('\n'),
    files: [
      { path: `docs/${'very-long-folder-name/'.repeat(6)}${'file'.repeat(20)}.md`, text: `# ${LONG_WORD}\n\n${LONG_URL}\n\n\`\`\`\n${'y'.repeat(400)}\n\`\`\`\n` },
      { path: 'scripts/wide.sh', text: `#!/bin/sh\necho ${'z'.repeat(500)}\n` }
    ]
  },
  ...many
]

/** The design's long-content skill (`?state=longcontent`, prototype `longSkill`), beside the seven. */
const LONG_NAME = 'an-unusually-long-skill-name-that-reaches-the-sixty-four-limit-x'
const LONG_DESCRIPTION = 'https://example.com/an/extremely/long/address/that/has/no/spaces/at/all/and/keeps/going/until/the/end/of/the/line/index.html?utm=1234567890'
const longcontent: Skill[] = [
  {
    id: 'long',
    name: LONG_NAME,
    description: LONG_DESCRIPTION,
    text: `---\nname: ${LONG_NAME}\ndescription: ${LONG_DESCRIPTION}\nversion: 12.34.56\ntags: [a-tag-that-is-far-too-long-to-fit-beside-anything-on-a-phone-screen, review]\n---\n# A long unbroken line\n${'Unbroken'.repeat(14)} ends here.\n\nRead https://example.com/docs/a/very/long/path/without/any/break/in/it/at/all/and/more/and/more/and/more/please.\n\n\`\`\`\nlet result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: ["X-Trace": traceID, "X-Tenant": tenantID])\n\`\`\`\n\n| Name | Owner | Last run | Duration | Result | Notes |\n| --- | --- | --- | --- | --- | --- |\n| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |\n`,
    files: [{ path: 'references/deeply/nested/folder/with-an-unreasonably-long-file-name-that-cannot-fit-in-a-row.md', text: '# A file with a long name\nThe row truncates its name in the middle.' }]
  },
  ...many
]

const state = params.get('state')
const backend =
  state === 'loadfail'
    ? createFailingBackend('The host didn’t answer. Check that it is running, then try again.')
    : createFakeBackend({ skills: state === 'empty' ? [] : state === 'wide' ? wide : state === 'longcontent' ? longcontent : many })
const methods: Record<string, (p: never) => Promise<unknown>> = {
  _skills: () => backend.rpc.skills(),
  _add_skill: (p) => backend.rpc.addSkill(p),
  _update_skill: (p) => backend.rpc.updateSkill(p),
  _remove_skill: (p) => backend.rpc.removeSkill(p)
}
const theme = params.get('theme') === 'dark' ? 'dark' : 'light'
const g = globalThis as Record<string, unknown>
g.RPC = { send_request: (_app: string, method: string, p: never) => methods[method]!(p) }
g.vos = {
  host: { theme, on: backend.events.on, on_context: () => () => {}, open_link: async () => {} },
  tracing: { warn: (...a: unknown[]) => console.warn('tracing.warn', ...a) }
}
