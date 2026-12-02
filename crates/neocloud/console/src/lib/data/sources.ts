import { bytes } from "$lib/format";
import type { CatalogApp, CatalogRelease, ExtraModule, Project, ProjectView, ReleaseRow, SourceHints, SourceKind, SourceKindView, WebhookView } from "$lib/types";

/** How each kind of release source reads in forms. Unknown kinds read like GitHub. */
export function sourceHints(kind: string): SourceHints {
  return kind === "gitlab"
    ? { defaultHost: "gitlab.com", hostPlaceholder: "host (empty: gitlab.com)", locationPlaceholder: "group/project or its URL", tokenPlaceholder: "token (read_api)" }
    : { defaultHost: "github.com", hostPlaceholder: "host (empty: github.com)", locationPlaceholder: "owner/repo or its URL", tokenPlaceholder: "token (read access)" };
}

export const sourceKindView = (kind: SourceKind): SourceKindView => ({ ...kind, ...sourceHints(kind.kind) });

/** The host a source is read from, without its scheme: the stored one, or the kind's default. */
export const hostLabel = (kind: string, host: string) => (host ? host.replace(/^https?:\/\//, "") : sourceHints(kind).defaultHost);

/** A newer release than the live one exists (the catalog's own `update_available` rule, for the project list that lacks it). */
export const hasUpdate = (source: NonNullable<Project["source"]>) => Boolean(source.latest && source.latest !== source.live);

/** A project as its card shows it: newer release, declared modules not granted, and a release held for approval. */
export const projectView = (project: Project): ProjectView => ({
  ...project,
  updateAvailable: project.source ? hasUpdate(project.source) : false,
  pendingModules: project.pending,
  heldRelease: project.source?.needs_approval ?? null,
});

/** The secret is the last path segment of the webhook URL, whatever its length or alphabet: show only its first characters. */
const maskSecret = (url: string) => url.replace(/[^/]+$/, (secret) => `${secret.slice(0, 6)}${"•".repeat(12)}`);

/** The webhook URL as this console reaches the node, and the same with the secret masked for the screen. */
export function webhookView(origin: string, webhook: CatalogApp["webhook"]): WebhookView {
  const url = `${origin}${webhook.path}`;
  return { url, display: maskSecret(url), help: webhook.help };
}

/** Each release with its archive size and what it may do: one with an archive that isn't live can be deployed, and previewed until built. */
export const releaseRows = (releases: CatalogRelease[], summaries: Record<string, string> = {}): ReleaseRow[] => releases.map((release) => ({
  ...release,
  extraModules: release.extra.map((module): ExtraModule => ({ module, summary: summaries[module] ?? "" })),
  size: release.asset_size == null || release.asset_size <= 1 ? "" : bytes(release.asset_size),
  canDeploy: Boolean(release.asset) && !release.live,
  canPreview: Boolean(release.asset) && !release.live && !release.revision,
}));
