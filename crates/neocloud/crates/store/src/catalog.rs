//! The source catalog's persistence: each catalog app's source (host, location, sealed token) and the releases synced
//! for it. The `source` service decides what to sync and build; this is where its state is kept.

use crate::Store;
use neocloud_ports::{Asset, Release};
use serde_json::Value;
use sqlx::Row;

/// An app in the catalog, its token and webhook token opened.
pub struct SourceRecord {
    pub app: String,
    /// The host's kind: `github`, `gitlab`.
    pub kind: String,
    /// The host's REST API.
    pub api: String,
    pub location: String,
    /// The asset pattern (`notes-*.tar.gz`); empty: the release's only package (`.tar.gz`, `.zip` or `.luau`).
    pub asset: String,
    pub auto_deploy: bool,
    pub previews: bool,
    pub token: Option<String>,
    /// The secret part of the app's webhook URL.
    pub hook_token: String,
    pub etag: Option<String>,
}

/// A source to store (or change): the token and webhook token are given plain and sealed here.
pub struct NewSource<'a> {
    pub app: &'a str,
    pub kind: &'a str,
    pub api: &'a str,
    pub location: &'a str,
    pub token: Option<&'a str>,
    pub who: &'a str,
    pub asset: &'a str,
    pub auto_deploy: bool,
    pub previews: bool,
    pub hook_token: &'a str,
    /// The source points somewhere else than before: the releases synced from the old one go.
    pub moved: bool,
}

/// What the dashboard shows of an app's source besides the stored settings.
pub struct SourceStatus {
    pub title: Option<String>,
    pub description: Option<String>,
    pub sync_error: Option<String>,
    pub synced_at: Option<f64>,
    pub who: Option<String>,
    /// The synced releases, newest first, as JSON objects (`live` marks the active revision's).
    pub releases: Value,
}

/// A release the host listed, with the asset the app's pattern picked (or why none).
pub struct ListedRelease<'a> {
    pub release: &'a Release,
    pub asset: Option<&'a Asset>,
    pub problem: Option<&'a str>,
}

/// A release seen for the first time.
pub struct NewRelease {
    pub tag: String,
    pub asset: Option<String>,
    pub problem: Option<String>,
}

/// The newest stable release of an app.
pub struct NewestStable {
    pub tag: String,
    pub status: String,
    /// Unix seconds.
    pub published_at: Option<f64>,
}

/// A release as the builder reads it.
pub struct ReleaseToBuild {
    pub name: String,
    pub asset: Option<String>,
    pub asset_url: Option<String>,
    /// The revision it was built into before, if it was.
    pub revision: Option<String>,
    pub error: Option<String>,
    /// The manifest's `name` and `description`, kept for held releases and sealed previews.
    pub manifest: Option<Value>,
}

/// How a build ended.
pub struct BuildOutcome<'a> {
    /// `deployed`, `preview`, `needs-approval` or `failed` (a held release is `superseded` once a newer one is held).
    pub status: &'a str,
    pub revision: Option<&'a str>,
    pub version: Option<&'a str>,
    pub failure: Option<&'a str>,
    /// For `needs-approval`: the modules the release declares beyond the app's grants.
    pub extra: &'a [String],
    /// The manifest's `name` and `description`, for the dashboard once the release goes live.
    pub manifest: Option<&'a Value>,
}

const COLUMNS: &str = "app, kind, api, location, asset, auto_deploy, previews, token, hook_token, etag";

impl Store {
    pub async fn source(&self, app: &str) -> anyhow::Result<Option<SourceRecord>> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM sources WHERE app = $1")))
            .bind(app)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|row| {
            let token: Option<String> = row.try_get(7)?;
            Ok(SourceRecord {
                app: row.try_get(0)?,
                kind: row.try_get(1)?,
                api: row.try_get(2)?,
                location: row.try_get(3)?,
                asset: row.try_get(4)?,
                auto_deploy: row.try_get(5)?,
                previews: row.try_get(6)?,
                token: token.map(|t| self.sealer.open(&t)).transpose()?,
                hook_token: self.sealer.open(&row.try_get::<String, _>(8)?)?,
                etag: row.try_get(9)?,
            })
        })
        .transpose()
    }

    /// Add the app to the catalog, or change its source, in one transaction. The app row is created if need be.
    pub async fn save_source(&self, source: &NewSource<'_>) -> anyhow::Result<()> {
        let sealed_token = source.token.map(|t| self.sealer.seal(t)).transpose()?;
        let sealed_hook = self.sealer.seal(source.hook_token)?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT INTO apps (name) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(source.app)
            .execute(&mut *tx)
            .await?;
        if source.moved {
            sqlx::query("DELETE FROM source_releases WHERE app = $1")
                .bind(source.app)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO sources (app, kind, api, location, token, who, asset, auto_deploy, previews, hook_token) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (app) DO UPDATE SET kind = excluded.kind, api = excluded.api, location = excluded.location, \
               token = excluded.token, who = excluded.who, asset = excluded.asset, auto_deploy = excluded.auto_deploy, \
               previews = excluded.previews, etag = NULL, checked_at = 'epoch'",
        )
        .bind(source.app)
        .bind(source.kind)
        .bind(source.api)
        .bind(source.location)
        .bind(sealed_token)
        .bind(source.who)
        .bind(source.asset)
        .bind(source.auto_deploy)
        .bind(source.previews)
        .bind(sealed_hook)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Stop following the releases: the source and the synced releases go. The app, its revisions and its data stay.
    pub async fn remove_source(&self, app: &str) -> anyhow::Result<bool> {
        let mut tx = self.pool.begin().await?;
        let removed = sqlx::query("DELETE FROM sources WHERE app = $1")
            .bind(app)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            > 0;
        sqlx::query("DELETE FROM source_releases WHERE app = $1").bind(app).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(removed)
    }

    pub async fn source_status(&self, app: &str) -> anyhow::Result<Option<SourceStatus>> {
        let row = sqlx::query(
            "SELECT s.title, s.description, s.sync_error, extract(epoch from s.synced_at)::float8, s.who, \
               (SELECT coalesce(json_agg(r ORDER BY r.published_at DESC NULLS LAST, r.tag DESC), '[]'::json) FROM ( \
                  SELECT tag, name, prerelease, extract(epoch from published_at)::float8 AS published_at, asset, asset_size, web_url, \
                    status, revision, error, version, extract(epoch from built_at)::float8 AS built_at, \
                    status = 'needs-approval' AS needs_approval, coalesce(extra, '[]'::jsonb) AS extra, \
                    revision IS NOT NULL AND revision = a.active_revision AS live \
                  FROM source_releases WHERE app = s.app) r) \
             FROM sources s LEFT JOIN apps a ON a.name = s.app WHERE s.app = $1",
        )
        .bind(app)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|row| {
                Ok::<_, sqlx::Error>(SourceStatus {
                    title: row.try_get(0)?,
                    description: row.try_get(1)?,
                    sync_error: row.try_get(2)?,
                    synced_at: row.try_get(3)?,
                    who: row.try_get(4)?,
                    releases: row.try_get(5)?,
                })
            })
            .transpose()?)
    }

    /// Record the outcome of a sync (`failure`: why it failed) and return what was recorded before it (`None`: the
    /// app is not in the catalog), so a failure is reported when it starts or changes and a recovery once.
    pub async fn record_sync(
        &self,
        app: &str,
        failure: Option<&str>,
    ) -> anyhow::Result<Option<Option<String>>> {
        Ok(sqlx::query_scalar::<_, Option<String>>(
            "UPDATE sources s SET synced_at = now(), sync_error = $2 FROM (SELECT sync_error FROM sources WHERE app = $1 FOR UPDATE) old \
             WHERE s.app = $1 RETURNING old.sync_error",
        )
        .bind(app)
        .bind(failure)
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Store the releases a host listed and the `ETag` of the listing. A release that gains its asset becomes
    /// available; a failed or built one keeps its state. Returns the releases not seen before.
    pub async fn record_releases(
        &self,
        app: &str,
        listed: &[ListedRelease<'_>],
        etag: Option<&str>,
    ) -> anyhow::Result<Vec<NewRelease>> {
        let mut found = Vec::new();
        let mut tx = self.pool.begin().await?;
        for ListedRelease { release, asset, problem } in listed {
            let inserted = sqlx::query(
                "INSERT INTO source_releases (app, tag, name, prerelease, published_at, asset, asset_url, asset_size, status, error, web_url) \
                 VALUES ($1, $2, $3, $4, $5::timestamptz, $6, $7, $8, CASE WHEN $6 IS NULL THEN 'no-asset' ELSE 'available' END, $9, $10) \
                 ON CONFLICT (app, tag) DO UPDATE SET name = excluded.name, prerelease = excluded.prerelease, web_url = excluded.web_url, \
                   published_at = excluded.published_at, asset = excluded.asset, asset_url = excluded.asset_url, \
                   asset_size = excluded.asset_size, \
                   status = CASE WHEN excluded.asset IS NULL AND source_releases.revision IS NULL THEN 'no-asset' \
                                 WHEN source_releases.status = 'no-asset' THEN 'available' ELSE source_releases.status END, \
                   error = CASE WHEN excluded.asset IS NULL AND source_releases.revision IS NULL THEN excluded.error \
                                WHEN source_releases.status = 'no-asset' THEN NULL ELSE source_releases.error END \
                 RETURNING (xmax = 0)",
            )
            .bind(app)
            .bind(&release.tag)
            .bind(&release.name)
            .bind(release.prerelease)
            .bind(&release.published_at)
            .bind(asset.map(|a| a.name.as_str()))
            .bind(asset.map(|a| a.url.as_str()))
            .bind(asset.and_then(|a| a.size))
            .bind(problem)
            .bind(&release.web_url)
            .fetch_one(&mut *tx)
            .await?
            .try_get::<bool, _>(0)?;
            if inserted {
                found.push(NewRelease {
                    tag: release.tag.clone(),
                    asset: asset.map(|a| a.name.clone()),
                    problem: problem.map(str::to_owned),
                });
            }
        }
        sqlx::query("UPDATE sources SET etag = $2 WHERE app = $1")
            .bind(app)
            .bind(etag)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(found)
    }

    pub async fn newest_stable_release(&self, app: &str) -> anyhow::Result<Option<NewestStable>> {
        let row = sqlx::query(
            "SELECT tag, status, extract(epoch from published_at)::float8 FROM source_releases WHERE app = $1 AND NOT prerelease \
             ORDER BY published_at DESC NULLS LAST, tag DESC LIMIT 1",
        )
        .bind(app)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|row| {
                Ok::<_, sqlx::Error>(NewestStable {
                    tag: row.try_get(0)?,
                    status: row.try_get(1)?,
                    published_at: row.try_get(2)?,
                })
            })
            .transpose()?)
    }

    /// Prereleases not built yet, published after `since` (unix seconds; `None`: all), oldest first.
    pub async fn available_prereleases(&self, app: &str, since: Option<f64>) -> anyhow::Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT tag FROM source_releases WHERE app = $1 AND prerelease AND status = 'available' \
             AND ($2::float8 IS NULL OR published_at > to_timestamp($2)) ORDER BY published_at",
        )
        .bind(app)
        .bind(since)
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn release_to_build(&self, app: &str, tag: &str) -> anyhow::Result<Option<ReleaseToBuild>> {
        let row = sqlx::query("SELECT name, asset_url, revision, error, manifest, asset FROM source_releases WHERE app = $1 AND tag = $2")
            .bind(app)
            .bind(tag)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row
            .map(|row| {
                Ok::<_, sqlx::Error>(ReleaseToBuild {
                    name: row.try_get(0)?,
                    asset_url: row.try_get(1)?,
                    revision: row.try_get(2)?,
                    error: row.try_get(3)?,
                    manifest: row.try_get(4)?,
                    asset: row.try_get(5)?,
                })
            })
            .transpose()?)
    }

    /// Mark a release as being built, unless another node is (a build older than ten minutes is taken to be dead).
    pub async fn claim_release(&self, app: &str, tag: &str) -> anyhow::Result<bool> {
        Ok(sqlx::query(
            "UPDATE source_releases SET status = 'building', built_at = now() WHERE app = $1 AND tag = $2 \
             AND (status <> 'building' OR built_at < now() - interval '10 minutes')",
        )
        .bind(app)
        .bind(tag)
        .execute(&self.pool)
        .await?
        .rows_affected()
            == 1)
    }

    pub async fn finish_release(
        &self,
        app: &str,
        tag: &str,
        outcome: &BuildOutcome<'_>,
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE source_releases SET status = $3, revision = coalesce($4, revision), version = coalesce($5, version), error = $6, extra = $7, manifest = $8, \
               built_at = now() WHERE app = $1 AND tag = $2",
        )
        .bind(app)
        .bind(tag)
        .bind(outcome.status)
        .bind(outcome.revision)
        .bind(outcome.version)
        .bind(outcome.failure)
        .bind((!outcome.extra.is_empty()).then(|| serde_json::json!(outcome.extra)))
        .bind(outcome.manifest)
        .execute(&mut *tx)
        .await?;
        if outcome.status == "needs-approval" {
            // only the newest held release waits: an older one is superseded (a person can still deploy it by hand)
            sqlx::query(
                "UPDATE source_releases o SET status = 'superseded' FROM source_releases n \
                 WHERE o.app = $1 AND n.app = $1 AND n.status = 'needs-approval' AND o.status = 'needs-approval' AND o.tag <> n.tag \
                   AND (o.published_at, o.tag) < (n.published_at, n.tag)",
            )
            .bind(app)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn record_archive_size(&self, app: &str, tag: &str, bytes: i64) -> anyhow::Result<()> {
        sqlx::query("UPDATE source_releases SET asset_size = $3 WHERE app = $1 AND tag = $2")
            .bind(app)
            .bind(tag)
            .bind(bytes)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// The app's name and description as its live release's manifest gave them.
    pub async fn set_source_title(
        &self,
        app: &str,
        title: Option<&str>,
        description: Option<&str>,
    ) -> anyhow::Result<()> {
        sqlx::query("UPDATE sources SET title = coalesce($2, title), description = coalesce($3, description) WHERE app = $1")
            .bind(app)
            .bind(title)
            .bind(description)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Claim a fetch for the app unless one started within `gap_secs`: a burst of webhook deliveries makes one.
    pub async fn claim_fetch(&self, app: &str, gap_secs: f64) -> anyhow::Result<bool> {
        Ok(sqlx::query("UPDATE sources SET checked_at = now() WHERE app = $1 AND checked_at < now() - make_interval(secs => $2)")
            .bind(app)
            .bind(gap_secs)
            .execute(&self.pool)
            .await?
            .rows_affected()
            == 1)
    }

    /// Claim up to `limit` apps not checked for `interval_secs` (each by one node: `SKIP LOCKED`), oldest check first.
    pub async fn claim_due_sources(&self, interval_secs: f64, limit: i64) -> anyhow::Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "UPDATE sources SET checked_at = now() WHERE app IN ( \
               SELECT app FROM sources WHERE checked_at < now() - make_interval(secs => $1) \
               ORDER BY checked_at FOR UPDATE SKIP LOCKED LIMIT $2) \
             RETURNING app",
        )
        .bind(interval_secs)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?)
    }
}
