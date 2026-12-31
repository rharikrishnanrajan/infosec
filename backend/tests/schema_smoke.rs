use std::collections::BTreeMap;

use backend::db::connect_pool;
use backend::models::{
    AccessLevel, Approval, ApprovalStatus, AuditChainStatus, AuditLogRow, Case, CaseMember,
    CaseStatus, ClassificationLevel, Department, DocumentComment, DocumentRow, DocumentShare,
    DocumentType, DocumentVersionRow, LegalHold, Notification, PasswordResetTokenRow,
    RetentionPolicy, TokenPurpose, UserRole, UserRow, UserStatus,
};
use sqlx::{FromRow, PgPool};

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
struct TableRlsRow {
    table_name: String,
    rls: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
struct ColumnInfoRow {
    table_name: String,
    column_name: String,
    udt_name: String,
    is_nullable: String,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
struct EnumLabelRow {
    enum_name: String,
    labels: Vec<String>,
}

type ExpectedCol = (&'static str, &'static str, &'static str);

fn expected_tables() -> BTreeMap<&'static str, Vec<ExpectedCol>> {
    BTreeMap::from([
        (
            "departments",
            vec![
                ("id", "uuid", "NO"),
                ("name", "text", "NO"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "users",
            vec![
                ("id", "uuid", "NO"),
                ("email", "text", "NO"),
                ("password_hash", "text", "YES"),
                ("full_name", "text", "NO"),
                ("badge_id", "text", "YES"),
                ("role", "user_role", "NO"),
                ("department_id", "uuid", "YES"),
                ("status", "user_status", "NO"),
                ("two_factor_enabled", "bool", "NO"),
                ("signing_public_key", "text", "YES"),
                ("key_fingerprint", "text", "YES"),
                ("failed_login_count", "int4", "NO"),
                ("locked_until", "timestamptz", "YES"),
                ("token_version", "int4", "NO"),
                ("last_login_at", "timestamptz", "YES"),
                ("created_at", "timestamptz", "NO"),
                ("updated_at", "timestamptz", "NO"),
            ],
        ),
        (
            "retention_policies",
            vec![
                ("id", "uuid", "NO"),
                ("name", "text", "NO"),
                ("applies_to", "_document_type", "NO"),
                ("retention_years", "int4", "YES"),
                ("keep_until_case_closed", "bool", "NO"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "cases",
            vec![
                ("id", "uuid", "NO"),
                ("case_number", "text", "NO"),
                ("title", "text", "NO"),
                ("description", "text", "YES"),
                ("classification", "classification_level", "NO"),
                ("status", "case_status", "NO"),
                ("lead_officer_id", "uuid", "NO"),
                ("created_by", "uuid", "NO"),
                ("created_at", "timestamptz", "NO"),
                ("updated_at", "timestamptz", "NO"),
                ("closed_at", "timestamptz", "YES"),
            ],
        ),
        (
            "case_members",
            vec![
                ("case_id", "uuid", "NO"),
                ("user_id", "uuid", "NO"),
                ("access", "access_level", "NO"),
                ("added_by", "uuid", "NO"),
                ("added_at", "timestamptz", "NO"),
            ],
        ),
        (
            "documents",
            vec![
                ("id", "uuid", "NO"),
                ("case_id", "uuid", "NO"),
                ("doc_type", "document_type", "NO"),
                ("title", "text", "NO"),
                ("classification", "classification_level", "NO"),
                ("tags", "_text", "NO"),
                ("extracted_text", "text", "YES"),
                ("approval_status", "approval_status", "NO"),
                ("retention_policy_id", "uuid", "YES"),
                ("current_version_id", "uuid", "YES"),
                ("created_by", "uuid", "NO"),
                ("created_at", "timestamptz", "NO"),
                ("updated_at", "timestamptz", "NO"),
                // Generated stored column; intentionally excluded from DocumentRow.
                ("search_vector", "tsvector", "YES"),
            ],
        ),
        (
            "document_versions",
            vec![
                ("id", "uuid", "NO"),
                ("document_id", "uuid", "NO"),
                ("version_no", "int4", "NO"),
                ("storage_path", "text", "NO"),
                ("file_name", "text", "NO"),
                ("mime_type", "text", "NO"),
                ("size_bytes", "int8", "NO"),
                ("sha256", "text", "NO"),
                ("signature", "text", "YES"),
                ("signed_by", "uuid", "YES"),
                ("signed_at", "timestamptz", "YES"),
                ("uploaded_by", "uuid", "NO"),
                ("uploaded_at", "timestamptz", "NO"),
            ],
        ),
        (
            "document_shares",
            vec![
                ("id", "uuid", "NO"),
                ("document_id", "uuid", "NO"),
                ("shared_with", "uuid", "NO"),
                ("shared_by", "uuid", "NO"),
                ("access", "access_level", "NO"),
                ("expires_at", "timestamptz", "YES"),
                ("revoked_at", "timestamptz", "YES"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "document_comments",
            vec![
                ("id", "uuid", "NO"),
                ("document_id", "uuid", "NO"),
                ("user_id", "uuid", "NO"),
                ("body", "text", "NO"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "approvals",
            vec![
                ("id", "uuid", "NO"),
                ("document_id", "uuid", "NO"),
                ("version_id", "uuid", "NO"),
                ("requested_by", "uuid", "NO"),
                ("reviewer_id", "uuid", "YES"),
                ("status", "approval_status", "NO"),
                ("comment", "text", "YES"),
                ("requested_at", "timestamptz", "NO"),
                ("decided_at", "timestamptz", "YES"),
            ],
        ),
        (
            "legal_holds",
            vec![
                ("id", "uuid", "NO"),
                ("document_id", "uuid", "NO"),
                ("reason", "text", "NO"),
                ("placed_by", "uuid", "NO"),
                ("placed_at", "timestamptz", "NO"),
                ("released_by", "uuid", "YES"),
                ("released_at", "timestamptz", "YES"),
            ],
        ),
        (
            "notifications",
            vec![
                ("id", "uuid", "NO"),
                ("user_id", "uuid", "NO"),
                ("type", "text", "NO"),
                ("message", "text", "NO"),
                ("document_id", "uuid", "YES"),
                ("read_at", "timestamptz", "YES"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "password_reset_tokens",
            vec![
                ("id", "uuid", "NO"),
                ("user_id", "uuid", "NO"),
                ("token_hash", "text", "NO"),
                ("purpose", "token_purpose", "NO"),
                ("expires_at", "timestamptz", "NO"),
                ("used_at", "timestamptz", "YES"),
                ("created_at", "timestamptz", "NO"),
            ],
        ),
        (
            "audit_log",
            vec![
                ("id", "int8", "NO"),
                ("occurred_at", "timestamptz", "NO"),
                ("user_id", "uuid", "YES"),
                ("user_email", "text", "YES"),
                ("action", "text", "NO"),
                ("entity_type", "text", "YES"),
                ("entity_id", "uuid", "YES"),
                ("case_id", "uuid", "YES"),
                ("details", "jsonb", "NO"),
                ("ip_address", "inet", "YES"),
                ("prev_hash", "text", "NO"),
                ("row_hash", "text", "NO"),
            ],
        ),
    ])
}

fn expected_enums() -> BTreeMap<&'static str, Vec<&'static str>> {
    BTreeMap::from([
        (
            "user_role",
            vec![
                "ADMIN",
                "INVESTIGATING_OFFICER",
                "PROSECUTOR",
                "COURT_CLERK",
                "FORENSIC_ANALYST",
                "AUDITOR",
            ],
        ),
        ("user_status", vec!["ACTIVE", "INVITED", "DISABLED"]),
        (
            "classification_level",
            vec!["PUBLIC", "CONFIDENTIAL", "SECRET"],
        ),
        (
            "case_status",
            vec![
                "UNDER_INVESTIGATION",
                "CHARGE_SHEET_FILED",
                "IN_COURT",
                "CLOSED",
            ],
        ),
        (
            "document_type",
            vec![
                "FIR",
                "POLICE_REPORT",
                "INVESTIGATION_RECORD",
                "WITNESS_STATEMENT",
                "CHARGE_SHEET",
                "COURT_FILING",
                "EVIDENCE_RECORD",
                "FORENSIC_REPORT",
                "LEGAL_NOTICE",
                "JUDGMENT",
                "MEMO",
                "OTHER",
            ],
        ),
        ("access_level", vec!["VIEW", "COMMENT", "UPLOAD", "EDIT"]),
        (
            "approval_status",
            vec!["NOT_REQUESTED", "PENDING", "APPROVED", "REJECTED"],
        ),
        ("token_purpose", vec!["RESET", "INVITE"]),
    ])
}

async fn round_trip_enum<T>(pool: &PgPool, pg_type: &str, values: &[T])
where
    T: Copy
        + PartialEq
        + std::fmt::Debug
        + Send
        + Unpin
        + sqlx::Type<sqlx::Postgres>
        + for<'q> sqlx::Encode<'q, sqlx::Postgres>
        + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
{
    let sql = format!("SELECT $1::public.{pg_type}");
    for &value in values {
        let (returned,): (T,) = sqlx::query_as(&sql)
            .bind(value)
            .fetch_one(pool)
            .await
            .unwrap_or_else(|e| panic!("failed round-trip for {pg_type}::{value:?}: {e}"));
        assert_eq!(returned, value, "enum round-trip mismatch for {pg_type}");
    }
}

#[tokio::test]
#[ignore = "requires live DATABASE_URL; read-only check against Supabase schema"]
async fn verify_schema_tables_columns_enums_and_queries() {
    let _ = dotenvy::dotenv();
    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL must be set to run ignored schema test");
    let pool = connect_pool(&database_url)
        .await
        .expect("failed to connect to database");

    let expected_tbls = expected_tables();

    // 1. Verify all 14 tables exist in public schema with RLS enabled.
    let tables: Vec<TableRlsRow> = sqlx::query_as(
        "SELECT c.relname AS table_name, c.relrowsecurity AS rls
         FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = 'public' AND c.relkind = 'r'
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .expect("failed to query pg_class");

    let actual_table_names: Vec<&str> = tables.iter().map(|t| t.table_name.as_str()).collect();
    let mut expected_table_names: Vec<&str> = expected_tbls.keys().copied().collect();
    expected_table_names.sort_unstable();
    assert_eq!(
        actual_table_names, expected_table_names,
        "public table list mismatch"
    );
    for t in &tables {
        assert!(t.rls, "RLS must be enabled on public.{}", t.table_name);
    }

    // 2. Compare every table's columns (name, udt_name, is_nullable) via information_schema.columns.
    let cols: Vec<ColumnInfoRow> = sqlx::query_as(
        "SELECT table_name, column_name, udt_name, is_nullable
         FROM information_schema.columns
         WHERE table_schema = 'public'
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .expect("failed to query information_schema.columns");

    let mut actual_cols: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    for c in cols {
        actual_cols.entry(c.table_name).or_default().push((
            c.column_name,
            c.udt_name,
            c.is_nullable,
        ));
    }

    for (table, exp) in &expected_tbls {
        let act = actual_cols
            .get(*table)
            .unwrap_or_else(|| panic!("missing columns for table public.{table}"));
        let exp_owned: Vec<(String, String, String)> = exp
            .iter()
            .map(|(n, t, nu)| ((*n).to_string(), (*t).to_string(), (*nu).to_string()))
            .collect();
        assert_eq!(
            act, &exp_owned,
            "column mismatch for public.{table} (name, udt_name, is_nullable)"
        );
    }
    for actual_table in actual_cols.keys() {
        assert!(
            expected_tbls.contains_key(actual_table.as_str()),
            "unexpected table in information_schema.columns: public.{actual_table}"
        );
    }

    // 3. Verify all 8 enum types and exact labels in order.
    let enums: Vec<EnumLabelRow> = sqlx::query_as(
        "SELECT t.typname AS enum_name,
                array_agg(e.enumlabel::text ORDER BY e.enumsortorder) AS labels
         FROM pg_type t
         JOIN pg_namespace n ON n.oid = t.typnamespace
         JOIN pg_enum e ON e.enumtypid = t.oid
         WHERE n.nspname = 'public'
         GROUP BY t.typname
         ORDER BY t.typname",
    )
    .fetch_all(&pool)
    .await
    .expect("failed to query pg_enum");

    let expected_en = expected_enums();
    let mut actual_en: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for e in enums {
        actual_en.insert(e.enum_name, e.labels);
    }
    assert_eq!(
        actual_en.len(),
        expected_en.len(),
        "enum count mismatch in public schema"
    );
    for (name, exp_labels) in &expected_en {
        let act_labels = actual_en
            .get(*name)
            .unwrap_or_else(|| panic!("missing enum public.{name}"));
        let exp_owned: Vec<String> = exp_labels.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(
            act_labels, &exp_owned,
            "enum labels mismatch for public.{name}"
        );
    }

    // 4. Round-trip every Rust enum variant through PostgreSQL.
    round_trip_enum(
        &pool,
        "user_role",
        &[
            UserRole::Admin,
            UserRole::InvestigatingOfficer,
            UserRole::Prosecutor,
            UserRole::CourtClerk,
            UserRole::ForensicAnalyst,
            UserRole::Auditor,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "user_status",
        &[
            UserStatus::Active,
            UserStatus::Invited,
            UserStatus::Disabled,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "classification_level",
        &[
            ClassificationLevel::Public,
            ClassificationLevel::Confidential,
            ClassificationLevel::Secret,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "case_status",
        &[
            CaseStatus::UnderInvestigation,
            CaseStatus::ChargeSheetFiled,
            CaseStatus::InCourt,
            CaseStatus::Closed,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "document_type",
        &[
            DocumentType::Fir,
            DocumentType::PoliceReport,
            DocumentType::InvestigationRecord,
            DocumentType::WitnessStatement,
            DocumentType::ChargeSheet,
            DocumentType::CourtFiling,
            DocumentType::EvidenceRecord,
            DocumentType::ForensicReport,
            DocumentType::LegalNotice,
            DocumentType::Judgment,
            DocumentType::Memo,
            DocumentType::Other,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "access_level",
        &[
            AccessLevel::View,
            AccessLevel::Comment,
            AccessLevel::Upload,
            AccessLevel::Edit,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "approval_status",
        &[
            ApprovalStatus::NotRequested,
            ApprovalStatus::Pending,
            ApprovalStatus::Approved,
            ApprovalStatus::Rejected,
        ],
    )
    .await;
    round_trip_enum(
        &pool,
        "token_purpose",
        &[TokenPurpose::Reset, TokenPurpose::Invite],
    )
    .await;

    // 5. Read-only SELECT across all 14 tables decoded into their exact row structs.
    let _: Vec<Department> =
        sqlx::query_as("SELECT id, name, created_at FROM public.departments LIMIT 5")
            .fetch_all(&pool)
            .await
            .expect("departments query failed");
    let _: Vec<UserRow> = sqlx::query_as(
        "SELECT id, email, password_hash, full_name, badge_id, role, department_id, status,
                two_factor_enabled, signing_public_key, key_fingerprint, failed_login_count,
                locked_until, token_version, last_login_at, created_at, updated_at
         FROM public.users LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("users query failed");
    let _: Vec<RetentionPolicy> = sqlx::query_as(
        "SELECT id, name, applies_to, retention_years, keep_until_case_closed, created_at
         FROM public.retention_policies LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("retention_policies query failed");
    let _: Vec<Case> = sqlx::query_as(
        "SELECT id, case_number, title, description, classification, status,
                lead_officer_id, created_by, created_at, updated_at, closed_at
         FROM public.cases LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("cases query failed");
    let _: Vec<CaseMember> = sqlx::query_as(
        "SELECT case_id, user_id, access, added_by, added_at
         FROM public.case_members LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("case_members query failed");
    let _: Vec<DocumentRow> = sqlx::query_as(
        "SELECT id, case_id, doc_type, title, classification, tags, extracted_text,
                approval_status, retention_policy_id, current_version_id, created_by,
                created_at, updated_at
         FROM public.documents LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("documents query failed");
    let _: Vec<DocumentVersionRow> = sqlx::query_as(
        "SELECT id, document_id, version_no, storage_path, file_name, mime_type,
                size_bytes, sha256, signature, signed_by, signed_at, uploaded_by, uploaded_at
         FROM public.document_versions LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("document_versions query failed");
    let _: Vec<DocumentShare> = sqlx::query_as(
        "SELECT id, document_id, shared_with, shared_by, access, expires_at, revoked_at, created_at
         FROM public.document_shares LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("document_shares query failed");
    let _: Vec<DocumentComment> = sqlx::query_as(
        "SELECT id, document_id, user_id, body, created_at
         FROM public.document_comments LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("document_comments query failed");
    let _: Vec<Approval> = sqlx::query_as(
        "SELECT id, document_id, version_id, requested_by, reviewer_id, status,
                comment, requested_at, decided_at
         FROM public.approvals LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("approvals query failed");
    let _: Vec<LegalHold> = sqlx::query_as(
        "SELECT id, document_id, reason, placed_by, placed_at, released_by, released_at
         FROM public.legal_holds LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("legal_holds query failed");
    let _: Vec<Notification> = sqlx::query_as(
        "SELECT id, user_id, type, message, document_id, read_at, created_at
         FROM public.notifications LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("notifications query failed");
    let _: Vec<PasswordResetTokenRow> = sqlx::query_as(
        "SELECT id, user_id, token_hash, purpose, expires_at, used_at, created_at
         FROM public.password_reset_tokens LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("password_reset_tokens query failed");
    let _: Vec<AuditLogRow> = sqlx::query_as(
        "SELECT id, occurred_at, user_id, user_email, action, entity_type, entity_id,
                case_id, details, ip_address, prev_hash, row_hash
         FROM public.audit_log LIMIT 5",
    )
    .fetch_all(&pool)
    .await
    .expect("audit_log query failed");

    // 6. Verify audit chain helper function.
    let chain: AuditChainStatus =
        sqlx::query_as("SELECT is_valid, first_broken_id FROM public.verify_audit_chain()")
            .fetch_one(&pool)
            .await
            .expect("verify_audit_chain query failed");
    assert!(
        chain.is_valid,
        "audit chain invalid starting at {:?}",
        chain.first_broken_id
    );
}
