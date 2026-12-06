import { api, apiPath } from "./client";
import { navigate } from "./route.svelte";
import { summariesOf } from "./grants";
import { poll } from "./poll.svelte";
import { hostLabel, releaseRows, sourceHints, webhookView } from "./sources";
import { useTask } from "./task.svelte";
import { projectsHref } from "$lib/links";
import type { CatalogApp, CatalogRelease, Grants, ReleaseAction, SourceChanges, SourceValues } from "$lib/types";

/** The releases page: the app's catalog entry (polled), and every change to its source and releases. */
export function releasesData(app: () => string) {
  const task = useTask<ReleaseAction>();
  const source = poll<CatalogApp>(() => apiPath`/api/apps/${app()}/source`, 4000, { releases: "array", webhook: { path: "string" } });
  // only for the summaries of the modules a held release adds
  const grants = poll<Grants>(() => apiPath`/api/apps/${app()}/grants`, 60_000, { offered: "array" });
  // undefined while loading, null when the app isn't in the catalog
  const view = $derived<CatalogApp | null | undefined>(source.status === 404 ? null : source.data);
  const loadFailure = $derived(source.status === 404 ? undefined : source.error);

  async function act(action: ReleaseAction, work: () => Promise<unknown>): Promise<boolean> {
    const done = await task.run(work, action);
    await source.reload();
    return done;
  }
  /** Change the source: the settings the page doesn't show are sent back as they are. */
  const putSource = (changes: SourceChanges & { url?: string; location?: string }) => {
    if (!view) return Promise.resolve();
    return api(apiPath`/api/apps/${app()}/source`, {
      method: "PUT",
      json: { location: view.location, asset: view.asset, auto_deploy: view.auto_deploy, previews: view.previews, ...changes },
    });
  };
  const save = async (changes: SourceChanges) => {
    if (!view) return;
    await act({ kind: "settings" }, () => putSource(changes));
  };
  return {
    get view() { return view; },
    get busy() { return task.action; },
    get error() { return task.failure ?? loadFailure ?? view?.sync_error ?? undefined; },
    get releases() { return view ? releaseRows(view.releases, summariesOf(grants.data)) : []; },
    get webhook() { return view ? webhookView(window.location.origin, view.webhook) : undefined; },
    get hostLabel() { return view ? hostLabel(view.kind, view.host) : ""; },
    get hints() { return sourceHints(view?.kind ?? ""); },
    save,
    /** Change the source itself: host, repository, token (left empty, the stored token is kept). */
    saveSource: (values: SourceValues) =>
      act({ kind: "source" }, () => putSource({ url: values.host, location: values.location, token: values.token || undefined })),
    removeToken: () => save({ token: "" }),
    sync: () => void act({ kind: "sync" }, () => api(apiPath`/api/apps/${app()}/source/sync`, { method: "POST" })),
    deploy: (release: CatalogRelease, action: "deploy" | "preview") =>
      void act({ kind: action, tag: release.tag }, async () => {
        const result = await api<{ needs_approval?: boolean; extra?: string[] }>(apiPath`/api/apps/${app()}/source/releases/${release.tag}/${action}`, { method: "POST" });
        if (result.needs_approval) throw new Error(`${release.tag} asks for modules this app has not been granted (${(result.extra ?? []).join(", ")}). Use Accept and deploy.`);
      }),
    /** Grant the modules a held release declares, then deploy it. */
    accept: (release: CatalogRelease) =>
      void act({ kind: "accept", tag: release.tag }, () => api(apiPath`/api/apps/${app()}/source/releases/${release.tag}/accept`, { method: "POST" })),
    remove: () => void act({ kind: "remove" }, async () => {
      await api(apiPath`/api/apps/${app()}/source`, { method: "DELETE" });
      navigate(projectsHref);
    }),
  };
}
