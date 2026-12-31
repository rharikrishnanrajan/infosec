use std::fmt;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::FromRow;
use sqlx::types::ipnetwork::IpNetwork;
use uuid::Uuid;

pub use shared::enums::{
    AccessLevel, ApprovalStatus, CaseStatus, ClassificationLevel, DocumentType, TokenPurpose,
    UserRole, UserStatus,
};
pub use shared::models::{
    Approval, AuditChainStatus, AuditLog, Case, CaseMember, Department, Document, DocumentComment,
    DocumentShare, DocumentVersion, LegalHold, Notification, RetentionPolicy, User,
};

/// Full database row for `public.users`. Kept in `backend` only so
/// `password_hash`, `failed_login_count`, `locked_until`, and `token_version`
/// never exist in `shared`.
#[derive(Clone, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub password_hash: Option<String>,
    pub full_name: String,
    pub badge_id: Option<String>,
    pub role: UserRole,
    pub department_id: Option<Uuid>,
    pub status: UserStatus,
    pub two_factor_enabled: bool,
    pub signing_public_key: Option<String>,
    pub key_fingerprint: Option<String>,
    pub failed_login_count: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub token_version: i32,
    pub last_login_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl fmt::Debug for UserRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserRow")
            .field("id", &self.id)
            .field("email", &self.email)
            .field(
                "password_hash",
                &self.password_hash.as_ref().map(|_| "[REDACTED]"),
            )
            .field("full_name", &self.full_name)
            .field("badge_id", &self.badge_id)
            .field("role", &self.role)
            .field("department_id", &self.department_id)
            .field("status", &self.status)
            .field("two_factor_enabled", &self.two_factor_enabled)
            .field("signing_public_key", &self.signing_public_key)
            .field("key_fingerprint", &self.key_fingerprint)
            .field("failed_login_count", &self.failed_login_count)
            .field("locked_until", &self.locked_until)
            .field("token_version", &self.token_version)
            .field("last_login_at", &self.last_login_at)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

impl From<UserRow> for User {
    fn from(row: UserRow) -> Self {
        Self {
            id: row.id,
            email: row.email,
            full_name: row.full_name,
            badge_id: row.badge_id,
            role: row.role,
            department_id: row.department_id,
            status: row.status,
            two_factor_enabled: row.two_factor_enabled,
            signing_public_key: row.signing_public_key,
            key_fingerprint: row.key_fingerprint,
            last_login_at: row.last_login_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Full database row for `public.documents` (excluding generated `search_vector`).
/// Kept in `backend` only so `extracted_text` is never exposed in `shared`.
#[derive(Debug, Clone, FromRow)]
pub struct DocumentRow {
    pub id: Uuid,
    pub case_id: Uuid,
    pub doc_type: DocumentType,
    pub title: String,
    pub classification: ClassificationLevel,
    pub tags: Vec<String>,
    pub extracted_text: Option<String>,
    pub approval_status: ApprovalStatus,
    pub retention_policy_id: Option<Uuid>,
    pub current_version_id: Option<Uuid>,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<DocumentRow> for Document {
    fn from(row: DocumentRow) -> Self {
        Self {
            id: row.id,
            case_id: row.case_id,
            doc_type: row.doc_type,
            title: row.title,
            classification: row.classification,
            tags: row.tags,
            approval_status: row.approval_status,
            retention_policy_id: row.retention_policy_id,
            current_version_id: row.current_version_id,
            created_by: row.created_by,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Full database row for `public.document_versions`.
/// Kept in `backend` only so `storage_path` is never exposed in `shared`.
#[derive(Debug, Clone, FromRow)]
pub struct DocumentVersionRow {
    pub id: Uuid,
    pub document_id: Uuid,
    pub version_no: i32,
    pub storage_path: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256: String,
    pub signature: Option<String>,
    pub signed_by: Option<Uuid>,
    pub signed_at: Option<DateTime<Utc>>,
    pub uploaded_by: Uuid,
    pub uploaded_at: DateTime<Utc>,
}

impl From<DocumentVersionRow> for DocumentVersion {
    fn from(row: DocumentVersionRow) -> Self {
        Self {
            id: row.id,
            document_id: row.document_id,
            version_no: row.version_no,
            file_name: row.file_name,
            mime_type: row.mime_type,
            size_bytes: row.size_bytes,
            sha256: row.sha256,
            signature: row.signature,
            signed_by: row.signed_by,
            signed_at: row.signed_at,
            uploaded_by: row.uploaded_by,
            uploaded_at: row.uploaded_at,
        }
    }
}

/// Database row for `public.password_reset_tokens`. Backend-only so
/// `token_hash` never exists in `shared`.
#[derive(Clone, FromRow)]
pub struct PasswordResetTokenRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub purpose: TokenPurpose,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl fmt::Debug for PasswordResetTokenRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordResetTokenRow")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("token_hash", &"[REDACTED]")
            .field("purpose", &self.purpose)
            .field("expires_at", &self.expires_at)
            .field("used_at", &self.used_at)
            .field("created_at", &self.created_at)
            .finish()
    }
}

/// Database row for `public.audit_log`. Maps PostgreSQL `inet` natively via `IpNetwork`.
#[derive(Debug, Clone, FromRow)]
pub struct AuditLogRow {
    pub id: i64,
    pub occurred_at: DateTime<Utc>,
    pub user_id: Option<Uuid>,
    pub user_email: Option<String>,
    pub action: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub case_id: Option<Uuid>,
    pub details: Value,
    pub ip_address: Option<IpNetwork>,
    pub prev_hash: String,
    pub row_hash: String,
}

impl From<AuditLogRow> for AuditLog {
    fn from(row: AuditLogRow) -> Self {
        Self {
            id: row.id,
            occurred_at: row.occurred_at,
            user_id: row.user_id,
            user_email: row.user_email,
            action: row.action,
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            case_id: row.case_id,
            details: row.details,
            ip_address: row.ip_address.map(|ip| ip.ip().to_string()),
            prev_hash: row.prev_hash,
            row_hash: row.row_hash,
        }
    }
}
