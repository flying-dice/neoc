import { ApiError, api, apiPath, errorMessage } from "./client";
import { navigate } from "./route.svelte";
import { summariesOf } from "./grants";
import { poll } from "./poll.svelte";
import { hostLabel, releaseRows, sourceHints, webhookView } from "./sources";
import { useTask } from "./task.svelte";
import { projectsHref } from "$lib/links";
import type { CatalogApp, CatalogRelease, Grants, ReleaseAction, SourceChanges, SourceValues } from "$lib/types";

/** The releases page: the app's catalog entry (polled), and every change to its source and releases. */
export function releasesData(app: () => string) {
  // undefined while loading, null when the app isn't in the catalog
  const state = $state({ view: undefined as CatalogApp | null | undefined, loadFailure: undefined as string | undefined });
  const task = useTask<ReleaseAction>();
  // only for the summaries of the modules a held release adds
  const grants = poll<Grants>(() => apiPath`/api/apps/${app()}/grants`, 60_000, { offered: "array" });

  async function load() {
    try {
      state.view = await api<CatalogApp>(apiPath`/api/apps/${app()}/source`, {}, { releases: "array", webhook: { path: "string" } });
      state.loadFailure = undefined;
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) state.view = null;
      else state.loadFailure = errorMessage(e);
    }
  }
  $effect(() => {
    void load();
    const timer = setInterval(load, 4000);
    return () => clearInterval(timer);
  });

  async function act(action: ReleaseAction, work: () => Promise<unknown>): Promise<boolean> {
    const done = await task.run(work, action);
    await load();
    return done;
  }
  const save = async (changes: SourceChanges) => {
    const view = state.view;
    if (!view) return;
    await act({ kind: "settings" }, () => api(apiPath`/api/apps/${app()}/source`, {
      method: "PUT",
      json: { location: view.location, asset: view.asset, auto_deploy: view.auto_deploy, previews: view.previews, ...changes },
    }));
  };
  return {
    state,
    get view() { return state.view; },
    get busy() { return task.action; },
    get error() { return task.failure ?? state.loadFailure ?? state.view?.sync_error ?? undefined; },
    get releases() { return state.view ? releaseRows(state.view.releases, summariesOf(grants.data)) : []; },
    get webhook() { return state.view ? webhookView(window.location.origin, state.view.webhook) : undefined; },
    get hostLabel() { return state.view ? hostLabel(state.view.kind, state.view.host) : ""; },
    get hints() { return sourceHints(state.view?.kind ?? ""); },
    save,
    /** Change the source itself: host, repository, token (left empty, the stored token is kept). */
    saveSource: (values: SourceValues) => act({ kind: "source" }, () => {
      const view = state.view;
      if (!view) return Promise.resolve();
      return api(apiPath`/api/apps/${app()}/source`, {
        method: "PUT",
        json: { url: values.host, location: values.location, token: values.token || undefined, asset: view.asset, auto_deploy: view.auto_deploy, previews: view.previews },
      });
    }),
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
