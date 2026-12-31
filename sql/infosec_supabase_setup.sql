-- =====================================================================
-- Infosec: complete Supabase setup (PostgreSQL + Storage)
-- Project: cobiuuizvfloffsapjeq
-- Run once: Supabase Dashboard -> SQL Editor -> paste all -> Run.
-- Intended for a NEW, empty project. Safe to run again, but it does not
-- change the columns of tables that already exist.
-- Contains no passwords or keys. The first admin is created by the Rust
-- backend from ADMIN_EMAIL / ADMIN_PASSWORD.
-- =====================================================================
begin;

-- ---------- 1. Enum types ----------
do $$
declare
  t record;
begin
  for t in select * from (values
    ('user_role',            $v$'ADMIN','INVESTIGATING_OFFICER','PROSECUTOR','COURT_CLERK','FORENSIC_ANALYST','AUDITOR'$v$),
    ('user_status',          $v$'ACTIVE','INVITED','DISABLED'$v$),
    ('classification_level', $v$'PUBLIC','CONFIDENTIAL','SECRET'$v$),
    ('case_status',          $v$'UNDER_INVESTIGATION','CHARGE_SHEET_FILED','IN_COURT','CLOSED'$v$),
    ('document_type',        $v$'FIR','POLICE_REPORT','INVESTIGATION_RECORD','WITNESS_STATEMENT','CHARGE_SHEET','COURT_FILING','EVIDENCE_RECORD','FORENSIC_REPORT','LEGAL_NOTICE','JUDGMENT','MEMO','OTHER'$v$),
    ('access_level',         $v$'VIEW','COMMENT','UPLOAD','EDIT'$v$),
    ('approval_status',      $v$'NOT_REQUESTED','PENDING','APPROVED','REJECTED'$v$),
    ('token_purpose',        $v$'RESET','INVITE'$v$)
  ) as x(name, labels)
  loop
    if to_regtype('public.' || t.name) is null then
      execute format('create type public.%I as enum (%s)', t.name, t.labels);
    end if;
  end loop;
end $$;

-- Needed by the generated search column (array_to_string is not IMMUTABLE).
create or replace function public.tags_to_text(tags text[])
returns text language sql immutable parallel safe set search_path = ''
as $$ select coalesce(pg_catalog.array_to_string(tags, ' '), '') $$;

-- ---------- 2. Tables ----------
create table if not exists public.departments (
  id          uuid primary key default gen_random_uuid(),
  name        text not null unique check (length(btrim(name)) between 1 and 150),
  created_at  timestamptz not null default now()
);

create table if not exists public.users (
  id                  uuid primary key default gen_random_uuid(),
  email               text not null check (length(email) <= 254 and position('@' in email) > 1),
  password_hash       text,
  full_name           text not null check (length(btrim(full_name)) between 1 and 150),
  badge_id            text unique,
  role                public.user_role not null,
  department_id       uuid references public.departments(id),
  status              public.user_status not null default 'INVITED',
  two_factor_enabled  boolean not null default false,
  signing_public_key  text,
  key_fingerprint     text,
  failed_login_count  integer not null default 0 check (failed_login_count >= 0),
  locked_until        timestamptz,
  token_version       integer not null default 0,
  last_login_at       timestamptz,
  created_at          timestamptz not null default now(),
  updated_at          timestamptz not null default now(),
  constraint active_user_has_password check (status <> 'ACTIVE' or password_hash is not null)
);
create unique index if not exists users_email_lower_uq on public.users (lower(email));

create table if not exists public.retention_policies (
  id                      uuid primary key default gen_random_uuid(),
  name                    text not null unique,
  applies_to              public.document_type[] not null default '{}',
  retention_years         integer check (retention_years > 0),
  keep_until_case_closed  boolean not null default false,
  created_at              timestamptz not null default now()
);

create table if not exists public.cases (
  id              uuid primary key default gen_random_uuid(),
  case_number     text not null unique check (length(btrim(case_number)) between 1 and 60),
  title           text not null check (length(btrim(title)) between 1 and 250),
  description     text,
  classification  public.classification_level not null default 'CONFIDENTIAL',
  status          public.case_status not null default 'UNDER_INVESTIGATION',
  lead_officer_id uuid not null references public.users(id),
  created_by      uuid not null references public.users(id),
  created_at      timestamptz not null default now(),
  updated_at      timestamptz not null default now(),
  closed_at       timestamptz
);

create table if not exists public.case_members (
  case_id   uuid not null references public.cases(id),
  user_id   uuid not null references public.users(id),
  access    public.access_level not null default 'VIEW',
  added_by  uuid not null references public.users(id),
  added_at  timestamptz not null default now(),
  primary key (case_id, user_id)
);

create table if not exists public.documents (
  id                  uuid primary key default gen_random_uuid(),
  case_id             uuid not null references public.cases(id),
  doc_type            public.document_type not null,
  title               text not null check (length(btrim(title)) between 1 and 250),
  classification      public.classification_level not null default 'CONFIDENTIAL',
  tags                text[] not null default '{}',
  extracted_text      text,
  approval_status     public.approval_status not null default 'NOT_REQUESTED',
  retention_policy_id uuid references public.retention_policies(id),
  current_version_id  uuid,
  created_by          uuid not null references public.users(id),
  created_at          timestamptz not null default now(),
  updated_at          timestamptz not null default now(),
  search_vector       tsvector generated always as (
      setweight(to_tsvector('english'::regconfig, coalesce(title, '')), 'A') ||
      setweight(to_tsvector('english'::regconfig, public.tags_to_text(tags)), 'B') ||
      setweight(to_tsvector('english'::regconfig,
        case when classification = 'SECRET' then ''
             else left(coalesce(extracted_text, ''), 500000) end), 'C')
  ) stored,
  constraint secret_text_not_indexed check (classification <> 'SECRET' or extracted_text is null)
);

create table if not exists public.document_versions (
  id           uuid primary key default gen_random_uuid(),
  document_id  uuid not null references public.documents(id),
  version_no   integer not null check (version_no > 0),
  storage_path text not null unique,
  file_name    text not null,
  mime_type    text not null,
  size_bytes   bigint not null check (size_bytes >= 0),
  sha256       text not null check (sha256 ~ '^[0-9a-f]{64}$'),
  signature    text,
  signed_by    uuid references public.users(id),
  signed_at    timestamptz,
  uploaded_by  uuid not null references public.users(id),
  uploaded_at  timestamptz not null default now(),
  unique (document_id, version_no),
  unique (document_id, id)
);

-- A document's current version must belong to that same document.
do $$
begin
  if not exists (select 1 from pg_constraint where conname = 'documents_current_version_fk') then
    alter table public.documents
      add constraint documents_current_version_fk
      foreign key (id, current_version_id)
      references public.document_versions (document_id, id)
      deferrable initially deferred;
  end if;
end $$;

create table if not exists public.document_shares (
  id          uuid primary key default gen_random_uuid(),
  document_id uuid not null references public.documents(id),
  shared_with uuid not null references public.users(id),
  shared_by   uuid not null references public.users(id),
  access      public.access_level not null default 'VIEW' check (access in ('VIEW','COMMENT')),
  expires_at  timestamptz,
  revoked_at  timestamptz,
  created_at  timestamptz not null default now()
);

create table if not exists public.document_comments (
  id          uuid primary key default gen_random_uuid(),
  document_id uuid not null references public.documents(id),
  user_id     uuid not null references public.users(id),
  body        text not null check (length(btrim(body)) between 1 and 5000),
  created_at  timestamptz not null default now()
);

create table if not exists public.approvals (
  id           uuid primary key default gen_random_uuid(),
  document_id  uuid not null references public.documents(id),
  version_id   uuid not null,
  requested_by uuid not null references public.users(id),
  reviewer_id  uuid references public.users(id),
  status       public.approval_status not null default 'PENDING' check (status <> 'NOT_REQUESTED'),
  comment      text,
  requested_at timestamptz not null default now(),
  decided_at   timestamptz,
  foreign key (document_id, version_id) references public.document_versions (document_id, id),
  constraint rejected_needs_comment
    check (status <> 'REJECTED' or length(btrim(coalesce(comment, ''))) > 0)
);
create unique index if not exists approvals_one_pending on public.approvals (document_id) where status = 'PENDING';

create table if not exists public.legal_holds (
  id          uuid primary key default gen_random_uuid(),
  document_id uuid not null references public.documents(id),
  reason      text not null check (length(btrim(reason)) > 0),
  placed_by   uuid not null references public.users(id),
  placed_at   timestamptz not null default now(),
  released_by uuid references public.users(id),
  released_at timestamptz
);
create unique index if not exists legal_holds_one_active on public.legal_holds (document_id) where released_at is null;

create table if not exists public.notifications (
  id          uuid primary key default gen_random_uuid(),
  user_id     uuid not null references public.users(id),
  type        text not null,
  message     text not null,
  document_id uuid references public.documents(id),
  read_at     timestamptz,
  created_at  timestamptz not null default now()
);

create table if not exists public.password_reset_tokens (
  id         uuid primary key default gen_random_uuid(),
  user_id    uuid not null references public.users(id),
  token_hash text not null unique,
  purpose    public.token_purpose not null default 'RESET',
  expires_at timestamptz not null,
  used_at    timestamptz,
  created_at timestamptz not null default now()
);

create sequence if not exists public.audit_log_id_seq;
create table if not exists public.audit_log (
  id          bigint primary key,
  occurred_at timestamptz not null,
  user_id     uuid,
  user_email  text,
  action      text not null,
  entity_type text,
  entity_id   uuid,
  case_id     uuid,
  details     jsonb not null default '{}'::jsonb,
  ip_address  inet,
  prev_hash   text not null,
  row_hash    text not null
);

-- ---------- 3. Indexes ----------
create index if not exists users_department_idx   on public.users (department_id);
create index if not exists cases_lead_idx         on public.cases (lead_officer_id);
create index if not exists cases_status_idx       on public.cases (status);
create index if not exists case_members_user_idx  on public.case_members (user_id);
create index if not exists documents_case_idx     on public.documents (case_id);
create index if not exists documents_search_idx   on public.documents using gin (search_vector);
create index if not exists documents_tags_idx     on public.documents using gin (tags);
create index if not exists shares_with_idx        on public.document_shares (shared_with);
create index if not exists shares_document_idx    on public.document_shares (document_id);
create index if not exists comments_document_idx  on public.document_comments (document_id);
create index if not exists approvals_status_idx   on public.approvals (status);
create index if not exists notifications_user_idx on public.notifications (user_id, read_at, created_at desc);
create index if not exists tokens_user_idx        on public.password_reset_tokens (user_id);
create index if not exists audit_time_idx         on public.audit_log (occurred_at desc);
create index if not exists audit_user_idx         on public.audit_log (user_id);
create index if not exists audit_case_idx         on public.audit_log (case_id);
create index if not exists audit_entity_idx       on public.audit_log (entity_type, entity_id);

-- ---------- 4. updated_at ----------
create or replace function public.set_updated_at()
returns trigger language plpgsql set search_path = ''
as $$ begin new.updated_at := pg_catalog.now(); return new; end $$;

drop trigger if exists users_updated_at on public.users;
create trigger users_updated_at before update on public.users
  for each row execute function public.set_updated_at();
drop trigger if exists cases_updated_at on public.cases;
create trigger cases_updated_at before update on public.cases
  for each row execute function public.set_updated_at();
drop trigger if exists documents_updated_at on public.documents;
create trigger documents_updated_at before update on public.documents
  for each row execute function public.set_updated_at();

-- ---------- 5. Hash-chained, append-only audit log ----------
create or replace function public.audit_row_hash(r public.audit_log)
returns text language sql stable set search_path = ''
as $$
  select pg_catalog.encode(pg_catalog.sha256(pg_catalog.convert_to(
    pg_catalog.jsonb_build_array(
      r.id, extract(epoch from r.occurred_at)::text, r.user_id, r.user_email, r.action,
      r.entity_type, r.entity_id, r.case_id, r.details,
      pg_catalog.host(r.ip_address), r.prev_hash
    )::text, 'UTF8')), 'hex')
$$;

create or replace function public.audit_log_chain()
returns trigger language plpgsql set search_path = ''
as $$
begin
  -- One writer at a time, so ids and hashes form a single chain.
  perform pg_catalog.pg_advisory_xact_lock(7241001);
  new.id := pg_catalog.nextval('public.audit_log_id_seq');
  new.occurred_at := pg_catalog.clock_timestamp();
  new.details := coalesce(new.details, '{}'::jsonb);
  select a.row_hash into new.prev_hash from public.audit_log a order by a.id desc limit 1;
  new.prev_hash := coalesce(new.prev_hash, pg_catalog.repeat('0', 64));
  new.row_hash := public.audit_row_hash(new);
  return new;
end $$;

create or replace function public.block_change()
returns trigger language plpgsql set search_path = ''
as $$ begin raise exception '% is not allowed on %', tg_op, tg_table_name; end $$;

drop trigger if exists audit_log_chain_bi on public.audit_log;
create trigger audit_log_chain_bi before insert on public.audit_log
  for each row execute function public.audit_log_chain();
drop trigger if exists audit_log_no_change on public.audit_log;
create trigger audit_log_no_change before update or delete on public.audit_log
  for each row execute function public.block_change();
drop trigger if exists audit_log_no_truncate on public.audit_log;
create trigger audit_log_no_truncate before truncate on public.audit_log
  for each statement execute function public.block_change();

create or replace function public.verify_audit_chain()
returns table (is_valid boolean, first_broken_id bigint)
language plpgsql stable set search_path = ''
as $$
declare
  r public.audit_log;
  expected_prev text := pg_catalog.repeat('0', 64);
begin
  for r in select * from public.audit_log order by id loop
    if r.prev_hash <> expected_prev or r.row_hash <> public.audit_row_hash(r) then
      return query select false, r.id;
      return;
    end if;
    expected_prev := r.row_hash;
  end loop;
  return query select true, null::bigint;
end $$;

-- ---------- 6. Immutable document versions ----------
create or replace function public.protect_document_version()
returns trigger language plpgsql set search_path = ''
as $$
begin
  if (to_jsonb(new) - array['signature','signed_by','signed_at'])
     is distinct from (to_jsonb(old) - array['signature','signed_by','signed_at']) then
    raise exception 'document version content is immutable';
  end if;
  if old.signature is not null and
     (new.signature, new.signed_by, new.signed_at)
       is distinct from (old.signature, old.signed_by, old.signed_at) then
    raise exception 'a signature cannot be replaced or removed';
  end if;
  return new;
end $$;

drop trigger if exists versions_protect on public.document_versions;
create trigger versions_protect before update on public.document_versions
  for each row execute function public.protect_document_version();
drop trigger if exists versions_no_delete on public.document_versions;
create trigger versions_no_delete before delete on public.document_versions
  for each row execute function public.block_change();
drop trigger if exists versions_no_truncate on public.document_versions;
create trigger versions_no_truncate before truncate on public.document_versions
  for each statement execute function public.block_change();

-- ---------- 7. Lock out the public Data API ----------
-- The publishable key is public. RLS with NO policies, plus revoked grants,
-- means it can read and write nothing. The backend connects as "postgres".
do $$
declare
  t text;
begin
  foreach t in array array[
    'departments','users','retention_policies','cases','case_members','documents',
    'document_versions','document_shares','document_comments','approvals',
    'legal_holds','notifications','password_reset_tokens','audit_log']
  loop
    execute format('alter table public.%I enable row level security', t);
    execute format('revoke all on table public.%I from anon, authenticated', t);
  end loop;
end $$;

revoke all on sequence public.audit_log_id_seq from anon, authenticated;
revoke execute on function
  public.tags_to_text(text[]), public.set_updated_at(), public.audit_row_hash(public.audit_log),
  public.audit_log_chain(), public.block_change(), public.verify_audit_chain(),
  public.protect_document_version()
from public, anon, authenticated;

-- ---------- 8. Private storage bucket (encrypted files only) ----------
-- 52428800 bytes = 50 MB, the Free plan's per-file maximum.
-- No policies are created on storage.objects: only the secret key has access.
insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('documents', 'documents', false, 52428800, array['application/octet-stream'])
on conflict (id) do update
  set public = excluded.public,
      file_size_limit = excluded.file_size_limit,
      allowed_mime_types = excluded.allowed_mime_types;

-- ---------- 9. Starter data ----------
insert into public.departments (name)
values ('Police'), ('Prosecution'), ('Court Registry'), ('Forensic Laboratory')
on conflict (name) do nothing;

commit;

-- ---------- Check (should show 14 tables, all with rls = true) ----------
select c.relname as table_name, c.relrowsecurity as rls
from pg_class c join pg_namespace n on n.oid = c.relnamespace
where n.nspname = 'public' and c.relkind = 'r'
order by 1;
