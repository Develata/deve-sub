//! Port traits for template and template version storage.

use async_trait::async_trait;

use deve_sub_kernel::{TemplateId, TemplateVersionId};

use super::error::TemplateError;
use super::{SubscriptionTemplate, TemplateVersion};

/// A page of templates in ascending ID order.
pub struct TemplatePage {
    /// Templates returned for the requested page.
    pub templates: Vec<SubscriptionTemplate>,
    /// The last returned ID if another template exists.
    pub next_cursor: Option<TemplateId>,
}

/// Storage boundary for template aggregates.
#[async_trait]
pub trait TemplateRepository: Send + Sync {
    /// Create a new template. Returns [`TemplateError::NameExists`] if the
    /// name is already taken.
    async fn create(&self, template: &SubscriptionTemplate) -> Result<(), TemplateError>;

    /// Atomically create a template and its first version (version 1) in a
    /// single transaction. Either both rows are committed or neither is.
    /// WHY: `create_template` was previously two separate repo calls; a
    /// failure between them left an orphaned template with no version
    /// (P1-2 A3).
    async fn create_with_version(
        &self,
        template: &SubscriptionTemplate,
        version: &TemplateVersion,
    ) -> Result<(), TemplateError>;

    /// Allocate MAX(history version) + 1 under the write transaction and return
    /// that committed number. Caller-provided version numbers are ignored.
    /// Atomically update a template's metadata and create a new active
    /// version in a single transaction. Deactivates the previous active
    /// version, inserts the new one, and updates the template aggregate.
    /// WHY: `update_template` was previously two separate repo calls; a
    /// failure between them left the template pointing to a non-existent
    /// active version (P1-2 A3).
    async fn update_with_version(
        &self,
        template: &SubscriptionTemplate,
        version: &TemplateVersion,
    ) -> Result<u64, TemplateError>;

    /// Find a template by ID.
    async fn find_by_id(
        &self,
        id: TemplateId,
    ) -> Result<Option<SubscriptionTemplate>, TemplateError>;

    /// Find a template by name.
    async fn find_by_name(&self, name: &str)
    -> Result<Option<SubscriptionTemplate>, TemplateError>;

    /// List templates with cursor pagination by `TemplateId`.
    async fn list(
        &self,
        cursor: Option<TemplateId>,
        limit: u32,
    ) -> Result<TemplatePage, TemplateError>;

    /// Update a template's metadata (name, description, active version,
    /// `updated_at`). Returns [`TemplateError::TemplateNotFound`] if the
    /// template does not exist.
    async fn update(&self, template: &SubscriptionTemplate) -> Result<(), TemplateError>;

    /// Delete a template and all its versions.
    async fn delete(&self, id: TemplateId) -> Result<(), TemplateError>;
}

/// Storage boundary for template version snapshots.
#[async_trait]
pub trait TemplateVersionRepository: Send + Sync {
    /// Create a new version and deactivate the previous active version for
    /// the same template in a single transaction. The caller is responsible
    /// for assigning the monotonic `version` number.
    async fn create(&self, version: &TemplateVersion) -> Result<(), TemplateError>;

    /// Find the active version for a template.
    async fn find_active(
        &self,
        template_id: TemplateId,
    ) -> Result<Option<TemplateVersion>, TemplateError>;

    /// Find a specific version by ID.
    async fn find_by_id(
        &self,
        id: TemplateVersionId,
    ) -> Result<Option<TemplateVersion>, TemplateError>;

    /// Find a specific version by `(template_id, version_number)`. Used by
    /// Subscription delivery when `template_version_pin` is set. Returns
    /// `None` if the template has no version with that number.
    async fn find_by_version_number(
        &self,
        template_id: TemplateId,
        version: u64,
    ) -> Result<Option<TemplateVersion>, TemplateError>;

    /// List versions newest first, exclusively below `before_version` if supplied.
    async fn list_for_template(
        &self,
        template_id: TemplateId,
        limit: u32,
        before_version: Option<u64>,
    ) -> Result<Vec<TemplateVersion>, TemplateError>;

    /// Activate a specific version, deactivating the currently active one.
    /// Used by rollback. Returns [`TemplateError::VersionNotFound`] if the
    /// version ID does not exist.
    async fn activate(
        &self,
        version_id: TemplateVersionId,
    ) -> Result<TemplateVersion, TemplateError>;
}
