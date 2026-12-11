//! The sealed `.app.ntar` behind a revision: kept whole, in its canonical form, beside the revision's bundle so any node can
//! load exactly the bytes that were admitted (see `neocloud_domain::ntar`).

use crate::{GrantChange, Store};
use neocloud_domain::bundle::Bundle;
use sqlx::{Postgres, Row, Transaction};
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub enum ArtifactTarget {
    #[default]
    CreateOrUpdate,
    /// A dependency install. An empty base requires an app with no active revision.
    Existing { base_revision: Option<String> },
}

pub enum ArtifactDeployment {
    Activated { revision: String, granted: BTreeSet<String> },
    UnknownApp,
    StaleRevision,
}

impl Store {
    /// Store a revision that came from an `.app.ntar` together with the archive (`tar`, canonical and uncompressed), make
    /// it active and announce it, in one transaction: a node that sees the revision can always fetch its archive. Returns
    /// the revision id and effective grants. A dependency's base revision is compared under the same row lock as activation.
    pub async fn deploy_artifact(
        &self,
        app: &str,
        label: &str,
        bundle: &Bundle,
        tar: &[u8],
        grants: &GrantChange<'_>,
        target: &ArtifactTarget,
    ) -> anyhow::Result<ArtifactDeployment> {
        let mut tx = self.pool.begin().await?;
        if let ArtifactTarget::Existing { base_revision } = target {
            let row = sqlx::query_scalar::<_, Option<String>>(
                "SELECT active_revision FROM apps WHERE name = $1 FOR UPDATE",
            )
            .bind(app)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(active) = row else { return Ok(ArtifactDeployment::UnknownApp) };
            if base_revision.as_ref().is_some_and(|base| active.as_deref().unwrap_or_default() != base) {
                return Ok(ArtifactDeployment::StaleRevision);
            }
        }
        let revision = Self::store_artifact_in(&mut tx, app, label, bundle, tar).await?;
        grants.apply(&mut tx, app).await?;
        Self::activate_in(&mut tx, app, &revision).await?;
        let granted = Self::grants_in(&mut *tx, app).await?;
        tx.commit().await?;
        Ok(ArtifactDeployment::Activated { revision, granted })
    }

    /// Store a sealed preview or held release with its canonical archive, without activating it or changing grants.
    pub async fn store_artifact_revision(
        &self,
        app: &str,
        label: &str,
        bundle: &Bundle,
        tar: &[u8],
    ) -> anyhow::Result<String> {
        let mut tx = self.pool.begin().await?;
        let revision = Self::store_artifact_in(&mut tx, app, label, bundle, tar).await?;
        tx.commit().await?;
        Ok(revision)
    }

    async fn store_artifact_in(
        tx: &mut Transaction<'_, Postgres>,
        app: &str,
        label: &str,
        bundle: &Bundle,
        tar: &[u8],
    ) -> anyhow::Result<String> {
        let info = bundle
            .ntar
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("a bundle with no .app.ntar has no artifact to store"))?;
        let revision = Self::store_in(tx, app, label, bundle).await?;
        sqlx::query(
            "INSERT INTO revision_artifacts (app, revision, digest, size, bytes) VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT DO NOTHING",
        )
        .bind(app)
        .bind(&revision)
        .bind(&info.digest)
        .bind(i64::try_from(tar.len())?)
        .bind(tar)
        .execute(&mut **tx)
        .await?;
        Ok(revision)
    }

    /// The archive of a revision and its recorded digest, when the revision came from an `.app.ntar`.
    pub async fn artifact(&self, app: &str, revision: &str) -> anyhow::Result<Option<(String, Vec<u8>)>> {
        let row =
            sqlx::query("SELECT digest, bytes FROM revision_artifacts WHERE app = $1 AND revision = $2")
                .bind(app)
                .bind(revision)
                .fetch_optional(&self.pool)
                .await?;
        row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
    }

    /// The persisted archive of a revision, without its bytes: its sha256 and size, when the revision came from an `.app.ntar`.
    pub async fn artifact_info(&self, app: &str, revision: &str) -> anyhow::Result<Option<(String, i64)>> {
        let row = sqlx::query("SELECT digest, size FROM revision_artifacts WHERE app = $1 AND revision = $2")
            .bind(app)
            .bind(revision)
            .fetch_optional(&self.pool)
            .await?;
        row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
    }
}
