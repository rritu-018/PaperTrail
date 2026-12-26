//! Integration tests that exercise the real Axum router against PostgreSQL and
//! the local private storage backend.
//!
//! Requirements:
//!   * a reachable PostgreSQL database containing a disposable test schema
//!     (default `postgres://papertrail@127.0.0.1:55432/papertrail_test`,
//!     override with `PAPERTRAIL_TEST_DATABASE_URL`)
//!   * permission to TRUNCATE the public tables (tests are serialized and each
//!     one starts from an empty database)
//!
//! The tests deliberately do not run OCR. Uploads are verified at the HTTP,
//! storage and job-queue layers; the worker is only started for the export
//! pipeline, which never invokes poppler or tesseract.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use chrono::NaiveDate;
use http_body_util::BodyExt;
use papertrail_core::models::{DocumentType, Extraction, Party};
use papertrail_server::config::{AppEnv, Config, ProviderMode};
use papertrail_server::state::{build_state, AppState};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::Row;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

/// The database is shared by every test in this binary, so tests take this lock
/// and truncate the application tables before running.
static DB_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const TEST_DB_FALLBACK: &str = "postgres://papertrail@127.0.0.1:55432/papertrail_test";

struct Session {
    cookie: String,
    user_id: Uuid,
    workspace_id: Uuid,
}

struct TestApp {
    state: Arc<AppState>,
    router: Router,
    _storage: tempfile::TempDir,
    _guard: tokio::sync::MutexGuard<'static, ()>,
}

impl TestApp {
    async fn new() -> Self {
        let guard = DB_LOCK.lock().await;
        let database_url = std::env::var("PAPERTRAIL_TEST_DATABASE_URL")
            .unwrap_or_else(|_| TEST_DB_FALLBACK.into());
        let storage = tempfile::tempdir().expect("create temp storage");
        let config = Config {
            env: AppEnv::Test,
            bind: "127.0.0.1:0".into(),
            database_url,
            db_max_connections: 5,
            public_origin: "http://localhost:3000".into(),
            extra_origins: vec![],
            storage_root: storage.path().to_path_buf(),
            storage_backend: "local".into(),
            vercel_blob_token: None,
            signing_secret: b"integration-test-secret-at-least-32-bytes".to_vec(),
            session_ttl_hours: 1,
            cookie_secure: false,
            max_upload_bytes: 1024 * 1024,
            max_files_per_upload: 10,
            provider_mode: ProviderMode::Deterministic,
            openai_api_key: None,
            openai_base_url: "https://api.openai.com/v1".into(),
            openai_model: "test".into(),
            ocr_timeout_seconds: 5,
            ai_timeout_seconds: 5,
            worker_concurrency: 1,
            worker_id: "integration-worker".into(),
            demo_enabled: false,
            dev_expose_reset_token: false,
            metrics_token: None,
            log_json: false,
        };
        let state = build_state(config)
            .await
            .expect("connect to PAPERTRAIL_TEST_DATABASE_URL");
        papertrail_server::db::migrate(&state.pool)
            .await
            .expect("apply migrations");
        truncate_all(&state).await;
        let router = papertrail_server::app(state.clone());
        Self {
            state,
            router,
            _storage: storage,
            _guard: guard,
        }
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("router should respond");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("read response body")
            .to_bytes()
            .to_vec();
        (status, headers, bytes)
    }

    async fn signup(&self, email: &str, name: &str, workspace: &str) -> Session {
        let request = self.json_request(
            Method::POST,
            "/api/v1/auth/signup",
            None,
            Some(json!({
                "email": email,
                "password": "integration-test-42",
                "display_name": name,
                "workspace_name": workspace,
            })),
            None,
        );
        let (status, headers, body) = self.send(request).await;
        assert_eq!(status, StatusCode::CREATED, "{}", body_text(&body));
        let parsed: Value = serde_json::from_slice(&body).expect("signup json");
        Session {
            cookie: session_cookie(&headers),
            user_id: parsed["user"]["id"].as_str().unwrap().parse().unwrap(),
            workspace_id: parsed["active_workspace_id"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap(),
        }
    }

    fn json_request(
        &self,
        method: Method,
        path: &str,
        cookie: Option<&str>,
        body: Option<Value>,
        workspace: Option<Uuid>,
    ) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(cookie) = cookie {
            builder = builder.header(header::COOKIE, cookie);
        }
        if let Some(workspace) = workspace {
            builder = builder.header("x-workspace-id", workspace.to_string());
        }
        let request = match body {
            Some(value) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        with_connect_info(request)
    }

    async fn upload(&self, cookie: &str, filename: &str, bytes: &[u8]) -> (StatusCode, Value) {
        self.upload_batch(cookie, None, &[(filename, bytes.to_vec())])
            .await
    }

    async fn upload_batch(
        &self,
        cookie: &str,
        workspace: Option<Uuid>,
        files: &[(&str, Vec<u8>)],
    ) -> (StatusCode, Value) {
        let boundary = "----papertrail-integration-boundary";
        let mut body = Vec::new();
        for (filename, bytes) in files {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"files\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        let mut builder = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/documents")
            .header(header::COOKIE, cookie)
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            );
        if let Some(workspace) = workspace {
            builder = builder.header("x-workspace-id", workspace.to_string());
        }
        let request = with_connect_info(builder.body(Body::from(body)).unwrap());
        let (status, _, body) = self.send(request).await;
        let parsed = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
        (status, parsed)
    }

    async fn insert_document(
        &self,
        workspace_id: Uuid,
        user_id: Uuid,
        filename: &str,
        vendor: &str,
        review_status: &str,
    ) -> Uuid {
        let id = Uuid::new_v4();
        let extraction = extraction(vendor);
        let extracted = serde_json::to_value(&extraction).unwrap();
        let approved = review_status == "approved";
        sqlx::query(
            "INSERT INTO documents
             (id, workspace_id, uploaded_by, original_filename, storage_path, mime_type,
              file_size_bytes, sha256, document_type, vendor_name, document_number,
              document_date, due_date, currency, subtotal, tax_amount, total_amount,
              purchase_order_number, payment_terms, processing_status, review_status,
              validation_status, extracted_data, provider, provider_model, approved_at,
              processed_at)
             VALUES ($1,$2,$3,$4,$5,'application/pdf',128,$6,'supplier_invoice',$7,'INV-1',
                     '2026-09-01','2026-09-15','USD',100.00,8.00,108.00,'PO-1','Net 14',
                     'completed',$8,'valid',$9,'deterministic-rules','rules-v1',
                     CASE WHEN $10 THEN now() ELSE NULL END, now())",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(user_id)
        .bind(filename)
        .bind(format!("documents/{id}.pdf"))
        .bind("0".repeat(64))
        .bind(vendor)
        .bind(review_status)
        .bind(extracted)
        .bind(approved)
        .execute(&self.state.pool)
        .await
        .expect("insert document");
        id
    }

    async fn activity_actions(&self, workspace_id: Uuid, entity_id: Uuid) -> Vec<String> {
        sqlx::query_scalar::<_, String>(
            "SELECT action FROM audit_events
             WHERE workspace_id = $1 AND entity_id = $2 ORDER BY created_at ASC",
        )
        .bind(workspace_id)
        .bind(entity_id)
        .fetch_all(&self.state.pool)
        .await
        .unwrap()
    }
}

fn with_connect_info(mut request: Request<Body>) -> Request<Body> {
    request
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 41000))));
    request
}

fn session_cookie(headers: &HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .filter(|pair| pair.starts_with("pt_session=") || pair.starts_with("pt_workspace="))
        .collect::<Vec<_>>()
        .join("; ")
}

fn session_only(cookie: &str) -> String {
    cookie
        .split("; ")
        .find(|pair| pair.starts_with("pt_session="))
        .expect("session cookie")
        .to_string()
}

fn body_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn dec(value: i64) -> Decimal {
    Decimal::new(value, 0)
}

fn extraction(vendor: &str) -> Extraction {
    Extraction {
        document_type: DocumentType::SupplierInvoice,
        vendor: Party {
            name: Some(vendor.to_string()),
            ..Default::default()
        },
        buyer: Party {
            name: Some("Test Buyer".into()),
            ..Default::default()
        },
        document_number: Some("INV-1".into()),
        document_date: NaiveDate::from_ymd_opt(2026, 9, 1),
        due_date: NaiveDate::from_ymd_opt(2026, 9, 15),
        currency: Some("USD".into()),
        subtotal: Some(dec(100)),
        tax_amount: Some(dec(8)),
        total_amount: Some(dec(108)),
        purchase_order_number: Some("PO-1".into()),
        payment_terms: Some("Net 14".into()),
        line_items: vec![],
        notes: None,
    }
}

async fn truncate_all(state: &AppState) {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename FROM pg_tables
         WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'",
    )
    .fetch_all(&state.pool)
    .await
    .expect("list tables");
    if tables.is_empty() {
        return;
    }
    let statement = format!(
        "TRUNCATE TABLE {} RESTART IDENTITY CASCADE",
        tables.join(", ")
    );
    sqlx::query(&statement)
        .execute(&state.pool)
        .await
        .expect("truncate application tables");
}

fn pdf_bytes(label: &str) -> Vec<u8> {
    format!("%PDF-1.4\n% {label}\n1 0 obj\n<<>>\nendobj\ntrailer\n<<>>\n%%EOF\n").into_bytes()
}

#[tokio::test]
async fn unauthenticated_and_cross_workspace_requests_are_rejected() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let alice = app
        .signup(
            &format!("alice-{suffix}@example.com"),
            "Alice",
            "Alice Workspace",
        )
        .await;
    let bob = app
        .signup(&format!("bob-{suffix}@example.com"), "Bob", "Bob Workspace")
        .await;

    let (status, body) = app
        .upload(&alice.cookie, "alice-invoice.pdf", &pdf_bytes("alice"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{}", body);
    let document_id: Uuid = body["results"][0]["document_id"]
        .as_str()
        .expect("uploaded document id")
        .parse()
        .unwrap();

    let request = app.json_request(
        Method::GET,
        &format!("/api/v1/documents/{document_id}"),
        Some(&alice.cookie),
        None,
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::OK);

    // Same id, different workspace: the lookup is scoped, so it must look absent.
    let request = app.json_request(
        Method::GET,
        &format!("/api/v1/documents/{document_id}"),
        Some(&bob.cookie),
        None,
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Asking for a workspace you are not a member of is forbidden, not silently
    // ignored.
    let request = app.json_request(
        Method::GET,
        "/api/v1/documents",
        Some(&bob.cookie),
        None,
        Some(alice.workspace_id),
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let request = app.json_request(Method::GET, "/api/v1/documents", None, None, None);
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn stale_workspace_cookie_falls_back_and_forged_header_stays_forbidden() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("cookie-{suffix}@example.com"),
            "Cookie User",
            "Cookie Workspace",
        )
        .await;

    // Simulate a cookie left behind after the user lost access to that
    // workspace. It must not turn every page into a 403.
    let stale_cookie = format!(
        "{}; pt_workspace={}",
        session_only(&user.cookie),
        Uuid::new_v4()
    );
    let request = app.json_request(
        Method::GET,
        "/api/v1/auth/me",
        Some(&stale_cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let me: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        me["active_workspace_id"].as_str().unwrap(),
        user.workspace_id.to_string(),
        "stale cookie falls back to the first membership"
    );

    let request = app.json_request(
        Method::GET,
        "/api/v1/documents",
        Some(&stale_cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));

    // An explicit header is a deliberate selection, so a non-membership stays
    // a hard failure rather than being silently downgraded.
    let request = app.json_request(
        Method::GET,
        "/api/v1/documents",
        Some(&user.cookie),
        None,
        Some(Uuid::new_v4()),
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Logout must clear both the session and the workspace selection.
    let request = app.json_request(
        Method::POST,
        "/api/v1/auth/logout",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, headers, _) = app.send(request).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let cleared: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_string)
        .collect();
    assert!(
        cleared
            .iter()
            .any(|cookie| cookie.starts_with("pt_session=;") && cookie.contains("Max-Age=0")),
        "session cookie is cleared: {cleared:?}"
    );
    assert!(
        cleared
            .iter()
            .any(|cookie| cookie.starts_with("pt_workspace=;") && cookie.contains("Max-Age=0")),
        "workspace cookie is cleared: {cleared:?}"
    );
}

#[tokio::test]
async fn upload_verifies_content_and_enqueues_one_job() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("upload-{suffix}@example.com"),
            "Uploader",
            "Upload Workspace",
        )
        .await;

    // A browser-supplied MIME type is never trusted: plain text is rejected.
    let (status, body) = app
        .upload(&user.cookie, "pretend-invoice.pdf", b"this is not a pdf")
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{}", body);
    assert!(body_text(&serde_json::to_vec(&body).unwrap()).contains("Unsupported file type"));

    // A PDF header without a trailer is treated as truncated.
    let (status, body) = app
        .upload(
            &user.cookie,
            "truncated.pdf",
            b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n",
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{}", body);
    assert!(body_text(&serde_json::to_vec(&body).unwrap()).contains("truncated"));

    let (status, body) = app
        .upload(&user.cookie, "valid.pdf", &pdf_bytes("valid"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{}", body);
    let document_id: Uuid = body["results"][0]["document_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let row = sqlx::query(
        "SELECT d.processing_status, d.mime_type, d.file_size_bytes, d.sha256
         FROM documents d WHERE d.id = $1 AND d.workspace_id = $2",
    )
    .bind(document_id)
    .bind(user.workspace_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("processing_status"), "queued");
    assert_eq!(row.get::<String, _>("mime_type"), "application/pdf");
    assert!(row.get::<i64, _>("file_size_bytes") > 0);
    assert_eq!(row.get::<String, _>("sha256").len(), 64);

    let jobs: Vec<(String, i32)> =
        sqlx::query_as("SELECT status, attempt_count FROM processing_jobs WHERE document_id = $1")
            .bind(document_id)
            .fetch_all(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(jobs.len(), 1, "exactly one processing job is queued");
    assert_eq!(jobs[0], ("queued".to_string(), 0));

    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE workspace_id = $1")
        .bind(user.workspace_id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(stored, 1, "failed uploads do not create document rows");
}

#[tokio::test]
async fn job_claim_is_exclusive_and_retries_with_backoff() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("jobs-{suffix}@example.com"),
            "Worker Test",
            "Jobs Workspace",
        )
        .await;
    let (status, body) = app
        .upload(&user.cookie, "queued.pdf", &pdf_bytes("queued"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{}", body);

    let first = papertrail_server::services::jobs::claim_job(&app.state.pool, "test-a")
        .await
        .unwrap()
        .expect("first claim returns the queued job");
    assert_eq!(first.attempt_count, 1);
    assert_eq!(first.job_type, "process_document");

    let second = papertrail_server::services::jobs::claim_job(&app.state.pool, "test-b")
        .await
        .unwrap();
    assert!(second.is_none(), "a leased job cannot be claimed twice");

    let status: String = sqlx::query_scalar("SELECT status FROM processing_jobs WHERE id = $1")
        .bind(first.id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(status, "running");

    let retried =
        papertrail_server::services::jobs::fail_job(&app.state.pool, &first, "boom", true)
            .await
            .unwrap();
    assert!(retried);
    let row = sqlx::query(
        "SELECT status, last_error, available_at > now() AS delayed
         FROM processing_jobs WHERE id = $1",
    )
    .bind(first.id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("status"), "queued");
    assert_eq!(row.get::<String, _>("last_error"), "boom");
    assert!(row.get::<bool, _>("delayed"));

    let early = papertrail_server::services::jobs::claim_job(&app.state.pool, "test-a")
        .await
        .unwrap();
    assert!(early.is_none(), "backoff keeps the retry unclaimable");

    sqlx::query("UPDATE processing_jobs SET available_at = now() WHERE id = $1")
        .bind(first.id)
        .execute(&app.state.pool)
        .await
        .unwrap();
    let second = papertrail_server::services::jobs::claim_job(&app.state.pool, "test-a")
        .await
        .unwrap()
        .expect("second attempt after the backoff is claimable once available");
    assert_eq!(second.attempt_count, 2);

    // Once attempts are exhausted the job becomes terminal.
    sqlx::query("UPDATE processing_jobs SET available_at = now() WHERE id = $1")
        .bind(second.id)
        .execute(&app.state.pool)
        .await
        .unwrap();
    let retried =
        papertrail_server::services::jobs::fail_job(&app.state.pool, &second, "still bad", true)
            .await
            .unwrap();
    assert!(retried);

    sqlx::query("UPDATE processing_jobs SET available_at = now() WHERE id = $1")
        .bind(second.id)
        .execute(&app.state.pool)
        .await
        .unwrap();
    let third = papertrail_server::services::jobs::claim_job(&app.state.pool, "test-a")
        .await
        .unwrap()
        .expect("third attempt is claimable");
    assert_eq!(third.attempt_count, 3);
    let retried =
        papertrail_server::services::jobs::fail_job(&app.state.pool, &third, "done", true)
            .await
            .unwrap();
    assert!(!retried, "the third attempt exhausts max_attempts");
    let failed: bool = sqlx::query_scalar(
        "SELECT status = 'failed' AND completed_at IS NOT NULL
         FROM processing_jobs WHERE id = $1",
    )
    .bind(first.id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert!(failed);
}

#[tokio::test]
async fn human_corrections_survive_a_validation_rerun() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("corrections-{suffix}@example.com"),
            "Reviewer",
            "Corrections Workspace",
        )
        .await;
    let document_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "correction.pdf",
            "Original Vendor",
            "not_reviewed",
        )
        .await;
    sqlx::query(
        "INSERT INTO document_fields
         (id, document_id, field_key, original_value, current_value, confidence,
          confidence_basis, source_page, evidence)
         VALUES ($1,$2,'vendor_name','Original Vendor','Original Vendor',0.97,
                 'provider_reported',1,'Original Vendor')",
    )
    .bind(Uuid::new_v4())
    .bind(document_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let request = app.json_request(
        Method::PATCH,
        &format!("/api/v1/documents/{document_id}/fields"),
        Some(&user.cookie),
        Some(json!({
            "corrections": [{"field_key": "vendor_name", "value": "Corrected Vendor"}],
            "note": "The printed vendor name was clearer than the OCR text.",
        })),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let detail: Value = serde_json::from_slice(&body).unwrap();
    let field = detail["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["field_key"] == "vendor_name")
        .expect("vendor field");
    assert_eq!(field["current_value"], "Corrected Vendor");
    assert_eq!(field["original_value"], "Original Vendor");
    assert_eq!(field["human_modified"], true);

    // Re-running validation must not reset the value to the extracted original.
    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/documents/{document_id}/validate"),
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let detail: Value = serde_json::from_slice(&body).unwrap();
    let field = detail["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|field| field["field_key"] == "vendor_name")
        .unwrap();
    assert_eq!(field["current_value"], "Corrected Vendor");
    assert_eq!(field["human_modified"], true);

    let row = sqlx::query(
        "SELECT current_value, original_value, human_modified, modified_by
         FROM document_fields WHERE document_id = $1 AND field_key = 'vendor_name'",
    )
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("current_value"), "Corrected Vendor");
    assert_eq!(row.get::<String, _>("original_value"), "Original Vendor");
    assert!(row.get::<bool, _>("human_modified"));
    assert_eq!(
        row.get::<Option<Uuid>, _>("modified_by"),
        Some(user.user_id)
    );

    let actions = app.activity_actions(user.workspace_id, document_id).await;
    assert!(actions.contains(&"document.field_corrected".to_string()));
    assert!(actions.contains(&"document.validation_rerun".to_string()));
}

#[tokio::test]
async fn correction_history_requires_note_and_records_before_after() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("history-{suffix}@example.com"),
            "History User",
            "History Workspace",
        )
        .await;
    let document_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "history.pdf",
            "Original Vendor",
            "not_reviewed",
        )
        .await;
    sqlx::query(
        "INSERT INTO document_fields
         (id, document_id, field_key, original_value, current_value, confidence,
          confidence_basis, source_page, evidence)
         VALUES ($1,$2,'vendor_name','Original Vendor','Original Vendor',0.97,
                 'provider_reported',1,'Original Vendor')",
    )
    .bind(Uuid::new_v4())
    .bind(document_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    // Corrections without an explanation are rejected before anything is written.
    let request = app.json_request(
        Method::PATCH,
        &format!("/api/v1/documents/{document_id}/fields"),
        Some(&user.cookie),
        Some(json!({
            "corrections": [{"field_key": "vendor_name", "value": "First Correction"}],
        })),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        body_text(&body)
    );
    assert!(
        body_text(&body).contains("\"field\":\"note\""),
        "the missing note is returned as a field error: {}",
        body_text(&body)
    );
    let rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM document_field_corrections WHERE document_id = $1",
    )
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(rows, 0, "rejected corrections write no history");

    for (value, note) in [
        (
            "First Correction",
            "The vendor name was clearer on the signed PDF.",
        ),
        (
            "Second Correction",
            "The buyer confirmed the legal entity name.",
        ),
    ] {
        let request = app.json_request(
            Method::PATCH,
            &format!("/api/v1/documents/{document_id}/fields"),
            Some(&user.cookie),
            Some(json!({
                "corrections": [{"field_key": "vendor_name", "value": value}],
                "note": note,
            })),
            None,
        );
        let (status, _, body) = app.send(request).await;
        assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    }

    let history: Vec<(Option<String>, Option<String>, String)> = sqlx::query_as(
        "SELECT previous_value, new_value, note FROM document_field_corrections
         WHERE document_id = $1 ORDER BY created_at ASC, id ASC",
    )
    .bind(document_id)
    .fetch_all(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(history.len(), 2, "one row per corrected field");
    assert_eq!(
        history[0],
        (
            Some("Original Vendor".to_string()),
            Some("First Correction".to_string()),
            "The vendor name was clearer on the signed PDF.".to_string()
        )
    );
    assert_eq!(
        history[1],
        (
            Some("First Correction".to_string()),
            Some("Second Correction".to_string()),
            "The buyer confirmed the legal entity name.".to_string()
        )
    );

    let mutation = sqlx::query(
        "UPDATE document_field_corrections SET note = 'rewritten' WHERE document_id = $1",
    )
    .bind(document_id)
    .execute(&app.state.pool)
    .await;
    assert!(
        mutation.is_err(),
        "correction history rows reject UPDATE at the database level"
    );

    let metadata: Value = sqlx::query_scalar(
        "SELECT metadata FROM audit_events
         WHERE workspace_id = $1 AND entity_id = $2 AND action = 'document.field_corrected'
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(user.workspace_id)
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(metadata["changes"][0]["field_key"], "vendor_name");
    assert_eq!(metadata["changes"][0]["previous_value"], "First Correction");
    assert_eq!(metadata["changes"][0]["new_value"], "Second Correction");
    assert_eq!(
        metadata["note"],
        "The buyer confirmed the legal entity name."
    );
}

#[tokio::test]
async fn reextraction_upsert_preserves_human_original_and_current_values() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("upsert-{suffix}@example.com"),
            "Upsert User",
            "Upsert Workspace",
        )
        .await;
    let document_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "upsert.pdf",
            "Extracted Vendor",
            "not_reviewed",
        )
        .await;
    for (field_key, original, current, human) in [
        ("vendor_name", "Extracted Vendor", "Human Vendor", true),
        ("document_number", "OLD-1", "OLD-1", false),
    ] {
        sqlx::query(
            "INSERT INTO document_fields
             (id, document_id, field_key, original_value, current_value, confidence,
              confidence_basis, human_modified)
             VALUES ($1,$2,$3,$4,$5,0.9,'provider_reported',$6)",
        )
        .bind(Uuid::new_v4())
        .bind(document_id)
        .bind(field_key)
        .bind(original)
        .bind(current)
        .bind(human)
        .execute(&app.state.pool)
        .await
        .unwrap();
    }

    // This is the exact upsert the worker runs after a fresh extraction.
    for (field_key, extracted) in [
        ("vendor_name", "New OCR Vendor"),
        ("document_number", "NEW-2"),
    ] {
        sqlx::query(papertrail_server::services::worker::FIELD_UPSERT_SQL)
            .bind(Uuid::new_v4())
            .bind(document_id)
            .bind(field_key)
            .bind(extracted)
            .bind(extracted)
            .bind(0.5_f64)
            .bind("heuristic")
            .bind(1_i32)
            .bind("new evidence")
            .bind("valid")
            .bind(json!([]))
            .execute(&app.state.pool)
            .await
            .unwrap();
    }

    let human = sqlx::query(
        "SELECT original_value, current_value, human_modified FROM document_fields
         WHERE document_id = $1 AND field_key = 'vendor_name'",
    )
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(
        human.get::<String, _>("original_value"),
        "Extracted Vendor",
        "re-extraction must not overwrite a human field's original value"
    );
    assert_eq!(human.get::<String, _>("current_value"), "Human Vendor");
    assert!(human.get::<bool, _>("human_modified"));

    let untouched = sqlx::query(
        "SELECT original_value, current_value FROM document_fields
         WHERE document_id = $1 AND field_key = 'document_number'",
    )
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(untouched.get::<String, _>("original_value"), "NEW-2");
    assert_eq!(untouched.get::<String, _>("current_value"), "NEW-2");
}

#[tokio::test]
async fn critical_override_requires_reason_and_owner_or_admin() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let owner = app
        .signup(
            &format!("owner-{suffix}@example.com"),
            "Owner",
            "Override Workspace",
        )
        .await;
    let member = app
        .signup(
            &format!("member-{suffix}@example.com"),
            "Member",
            "Member Workspace",
        )
        .await;
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'member')",
    )
    .bind(owner.workspace_id)
    .bind(member.user_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let document_id = app
        .insert_document(
            owner.workspace_id,
            owner.user_id,
            "critical.pdf",
            "Blocked Vendor",
            "not_reviewed",
        )
        .await;
    sqlx::query(
        "UPDATE documents SET processing_status = 'review_required', validation_status = 'invalid'
         WHERE id = $1",
    )
    .bind(document_id)
    .execute(&app.state.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO validation_results
         (id, document_id, rule_id, field_key, severity, status, message, rule_version)
         VALUES ($1,$2,'totals.mismatch','total_amount','critical','failed',
                 'Total does not match subtotal plus tax.','1')",
    )
    .bind(Uuid::new_v4())
    .bind(document_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let approve = |cookie: &str, body: Value, workspace: Option<Uuid>| {
        app.json_request(
            Method::POST,
            &format!("/api/v1/documents/{document_id}/approve"),
            Some(cookie),
            Some(body),
            workspace,
        )
    };

    let (status, _, body) = app.send(approve(&owner.cookie, json!({}), None)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{}", body_text(&body));
    assert!(body_text(&body).contains("explicitly overridden"));

    let (status, _, body) = app
        .send(approve(
            &owner.cookie,
            json!({"override_reason": "short"}),
            None,
        ))
        .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        body_text(&body)
    );

    // Members may approve clean documents but cannot waive critical failures.
    let (status, _, body) = app
        .send(approve(
            &member.cookie,
            json!({"override_reason": "Member tries to waive this critical failure."}),
            Some(owner.workspace_id),
        ))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", body_text(&body));

    let (status, _, body) = app
        .send(approve(
            &owner.cookie,
            json!({"override_reason": "Vendor confirmed the arithmetic is correct on the phone."}),
            None,
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let detail: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(detail["document"]["review_status"], "approved");
    assert_eq!(
        detail["validations"][0]["status"], "waived",
        "overridden validations are marked waived, not passed"
    );
    assert!(detail["approval_blockers"].as_array().unwrap().is_empty());

    let waived: String = sqlx::query_scalar(
        "SELECT status FROM validation_results WHERE document_id = $1 AND rule_id = 'totals.mismatch'",
    )
    .bind(document_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(waived, "waived");
    let actions = app.activity_actions(owner.workspace_id, document_id).await;
    assert!(actions.contains(&"document.critical_override".to_string()));
    assert!(actions.contains(&"review.approved".to_string()));
}

#[tokio::test]
async fn duplicates_are_scoped_and_resolvable() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let alice = app
        .signup(
            &format!("dup-a-{suffix}@example.com"),
            "Alice",
            "Duplicate Workspace",
        )
        .await;
    let bob = app
        .signup(
            &format!("dup-b-{suffix}@example.com"),
            "Bob",
            "Other Workspace",
        )
        .await;
    let first = app
        .insert_document(
            alice.workspace_id,
            alice.user_id,
            "first.pdf",
            "Acme",
            "not_reviewed",
        )
        .await;
    let second = app
        .insert_document(
            alice.workspace_id,
            alice.user_id,
            "second.pdf",
            "Acme",
            "not_reviewed",
        )
        .await;
    let duplicate_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO duplicate_candidates
         (id, workspace_id, document_id, candidate_document_id, match_score, match_reasons)
         VALUES ($1,$2,$3,$4,92,'[\"same vendor, amount and date\"]'::jsonb)",
    )
    .bind(duplicate_id)
    .bind(alice.workspace_id)
    .bind(first)
    .bind(second)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/duplicates/{duplicate_id}/resolve"),
        Some(&bob.cookie),
        Some(json!({"resolution": "not_duplicate"})),
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/duplicates/{duplicate_id}/resolve"),
        Some(&alice.cookie),
        Some(json!({"resolution": "confirmed"})),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let status_value: String =
        sqlx::query_scalar("SELECT status FROM duplicate_candidates WHERE id = $1")
            .bind(duplicate_id)
            .fetch_one(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(status_value, "confirmed");
    let actions = app.activity_actions(alice.workspace_id, duplicate_id).await;
    assert!(actions.contains(&"duplicate.confirmed".to_string()));
}

#[tokio::test]
async fn export_jobs_generate_injection_safe_csv() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("export-{suffix}@example.com"),
            "Exporter",
            "Export Workspace",
        )
        .await;
    app.insert_document(
        user.workspace_id,
        user.user_id,
        "odd,\"name\".pdf",
        "=cmd|' /C calc'!A0",
        "approved",
    )
    .await;
    app.insert_document(
        user.workspace_id,
        user.user_id,
        "unapproved.pdf",
        "Unapproved Vendor",
        "not_reviewed",
    )
    .await;

    let request = app.json_request(
        Method::POST,
        "/api/v1/exports",
        Some(&user.cookie),
        Some(json!({})),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{}", body_text(&body));
    let export_id: Uuid = serde_json::from_slice::<Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let approved_only: String =
        sqlx::query_scalar("SELECT filter_metadata->>'approved_only' FROM exports WHERE id = $1")
            .bind(export_id)
            .fetch_one(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(
        approved_only, "true",
        "an export without explicit filters defaults to approved-only"
    );

    let shutdown = CancellationToken::new();
    let worker = tokio::spawn(papertrail_server::services::worker::run_worker(
        app.state.clone(),
        shutdown.clone(),
    ));
    let mut completed = None;
    for _ in 0..100 {
        let status: String = sqlx::query_scalar("SELECT status FROM exports WHERE id = $1")
            .bind(export_id)
            .fetch_one(&app.state.pool)
            .await
            .unwrap();
        if status == "completed" || status == "failed" {
            completed = Some(status);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    shutdown.cancel();
    let _ = worker.await;
    assert_eq!(completed.as_deref(), Some("completed"));

    let request = app.json_request(
        Method::GET,
        &format!("/api/v1/exports/{export_id}/download"),
        Some(&user.cookie),
        None,
        None,
    );
    let (status, headers, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    assert!(headers
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    let csv = body_text(&body);
    assert!(csv.starts_with('\u{feff}'), "UTF-8 BOM for spreadsheets");
    assert!(csv.contains("original_filename"), "header row present");
    assert!(
        csv.contains("'=cmd|' /C calc'!A0"),
        "formula cells are neutralized: {csv}"
    );
    assert!(
        csv.contains("\"odd,\"\"name\"\".pdf\""),
        "quotes and commas are RFC 4180 escaped: {csv}"
    );
    assert!(
        !csv.contains("unapproved.pdf") && !csv.contains("Unapproved Vendor"),
        "the default export excludes unapproved rows: {csv}"
    );

    let explicit = papertrail_server::services::documents::DocumentFilters {
        approved_only: false,
        page_size: 100,
        ..Default::default()
    };
    let all_rows = papertrail_server::services::documents::export_rows(
        &app.state.pool,
        user.workspace_id,
        &explicit,
    )
    .await
    .unwrap();
    assert_eq!(
        all_rows.len(),
        2,
        "an explicit opt-out includes unapproved rows"
    );
}

#[tokio::test]
async fn mixed_upload_batches_report_partial_failures_and_reviewers_cannot_upload() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let owner = app
        .signup(
            &format!("batch-owner-{suffix}@example.com"),
            "Batch Owner",
            "Batch Workspace",
        )
        .await;

    let (status, body) = app
        .upload_batch(
            &owner.cookie,
            None,
            &[
                ("good.pdf", pdf_bytes("good")),
                ("spoofed.pdf", b"not a pdf at all".to_vec()),
                ("truncated.pdf", b"%PDF-1.7\nno trailer".to_vec()),
            ],
        )
        .await;
    assert_eq!(status, StatusCode::MULTI_STATUS, "{}", body);
    let results = body["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(
        results
            .iter()
            .filter(|result| result["status"] == "queued")
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|result| result["status"] == "failed")
            .count(),
        2
    );

    let reviewer = app
        .signup(
            &format!("batch-reviewer-{suffix}@example.com"),
            "Reviewer",
            "Reviewer Workspace",
        )
        .await;
    sqlx::query(
        "INSERT INTO workspace_members (workspace_id, user_id, role) VALUES ($1, $2, 'reviewer')",
    )
    .bind(owner.workspace_id)
    .bind(reviewer.user_id)
    .execute(&app.state.pool)
    .await
    .unwrap();
    let (status, body) = app
        .upload_batch(
            &reviewer.cookie,
            Some(owner.workspace_id),
            &[("reviewer.pdf", pdf_bytes("reviewer"))],
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", body);

    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE workspace_id = $1")
        .bind(owner.workspace_id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(stored, 1, "only the valid file in the batch was stored");
}

#[tokio::test]
async fn upload_batch_limit_allows_ten_and_rejects_over_limit_without_writes() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("limit-{suffix}@example.com"),
            "Batch Limit",
            "Batch Limit Workspace",
        )
        .await;

    let six: Vec<(String, Vec<u8>)> = (0..6)
        .map(|idx| {
            let name = format!("batch-{idx}.pdf");
            let bytes = pdf_bytes(&name);
            (name, bytes)
        })
        .collect();
    let six_refs: Vec<(&str, Vec<u8>)> = six
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();
    let (status, body) = app.upload_batch(&user.cookie, None, &six_refs).await;
    assert_eq!(status, StatusCode::CREATED, "{}", body);
    assert_eq!(body["results"].as_array().unwrap().len(), 6);
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE workspace_id = $1")
        .bind(user.workspace_id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(stored, 6);

    let over: Vec<(String, Vec<u8>)> = (0..11)
        .map(|idx| {
            let name = format!("over-{idx}.pdf");
            let bytes = pdf_bytes(&name);
            (name, bytes)
        })
        .collect();
    let over_refs: Vec<(&str, Vec<u8>)> = over
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();
    let (status, body) = app.upload_batch(&user.cookie, None, &over_refs).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", body);
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("at most 10 files"),
        "limit message names the configured limit: {body}"
    );
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE workspace_id = $1")
        .bind(user.workspace_id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(stored, 6, "an over-limit batch writes no documents");
    let jobs: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM processing_jobs WHERE workspace_id = $1 AND job_type = 'process_document'",
    )
    .bind(user.workspace_id)
    .fetch_one(&app.state.pool)
    .await
    .unwrap();
    assert_eq!(jobs, 6, "an over-limit batch enqueues no extra jobs");
}

#[tokio::test]
async fn filters_escape_wildcards_and_reject_invalid_ranges() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("filters-{suffix}@example.com"),
            "Filter User",
            "Filter Workspace",
        )
        .await;
    app.insert_document(
        user.workspace_id,
        user.user_id,
        "percent.pdf",
        "100% Cotton Ltd",
        "approved",
    )
    .await;
    app.insert_document(
        user.workspace_id,
        user.user_id,
        "wildcard.pdf",
        "100X Cotton Ltd",
        "approved",
    )
    .await;

    // '%' must be treated as a literal search character, not a SQL wildcard.
    let request = app.json_request(
        Method::GET,
        "/api/v1/documents?search=100%25",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let list: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["vendor_name"], "100% Cotton Ltd");

    let request = app.json_request(
        Method::GET,
        "/api/v1/documents?from=2026-10-10&to=2026-10-01",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{}", body_text(&body));

    // Pagination input is clamped instead of used to build unsafe SQL.
    let request = app.json_request(
        Method::GET,
        "/api/v1/documents?page=0&page_size=500",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK);
    let list: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(list["page"], 1);
    assert_eq!(list["page_size"], 100);
}

#[tokio::test]
async fn failed_documents_cannot_be_approved_or_rejected() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("failed-{suffix}@example.com"),
            "Failed User",
            "Failed Workspace",
        )
        .await;
    let document_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "failed.pdf",
            "Broken Vendor",
            "not_reviewed",
        )
        .await;
    sqlx::query(
        "UPDATE documents SET processing_status = 'failed', validation_status = 'not_validated'
         WHERE id = $1",
    )
    .bind(document_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/documents/{document_id}/approve"),
        Some(&user.cookie),
        Some(json!({})),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::CONFLICT, "{}", body_text(&body));
    assert!(body_text(&body).contains("processing has completed"));

    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/documents/{document_id}/reject"),
        Some(&user.cookie),
        Some(json!({"reason": "Too damaged to use"})),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::CONFLICT, "{}", body_text(&body));

    let request = app.json_request(
        Method::POST,
        &format!("/api/v1/documents/{document_id}/reject"),
        Some(&user.cookie),
        Some(json!({"reason": "x"})),
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn review_queue_counts_only_active_review_required_items() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let user = app
        .signup(
            &format!("review-queue-{suffix}@example.com"),
            "Review Queue User",
            "Review Queue Workspace",
        )
        .await;

    let pending_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "pending.pdf",
            "Pending Vendor",
            "not_reviewed",
        )
        .await;
    let active_in_review_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "active-in-review.pdf",
            "Active Review Vendor",
            "in_review",
        )
        .await;
    let stale_in_review_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "stale-in-review.pdf",
            "Stale Review Vendor",
            "in_review",
        )
        .await;
    let failed_id = app
        .insert_document(
            user.workspace_id,
            user.user_id,
            "failed.pdf",
            "Failed Vendor",
            "not_reviewed",
        )
        .await;

    sqlx::query(
        "UPDATE documents
         SET processing_status = CASE
             WHEN id = $1 THEN 'review_required'
             WHEN id = $2 THEN 'review_required'
             WHEN id = $3 THEN 'completed'
             WHEN id = $4 THEN 'failed'
             ELSE processing_status
         END
         WHERE id IN ($1, $2, $3, $4)",
    )
    .bind(pending_id)
    .bind(active_in_review_id)
    .bind(stale_in_review_id)
    .bind(failed_id)
    .execute(&app.state.pool)
    .await
    .unwrap();

    let request = app.json_request(
        Method::GET,
        "/api/v1/review",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    let queue: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(
        queue["total"], 2,
        "only review-required items are in the queue"
    );
    assert_eq!(
        queue["pending"], 2,
        "pending counts active not_reviewed + in_review"
    );
    assert_eq!(
        queue["in_review"], 1,
        "in_review excludes stale rows outside review_required"
    );
    assert_eq!(
        queue["failed"], 1,
        "failed count remains visible for workspace triage"
    );
}

#[tokio::test]
async fn password_reset_tokens_are_single_use_and_revoke_sessions() {
    let app = TestApp::new().await;
    let suffix = Uuid::new_v4().simple().to_string();
    let email = format!("reset-{suffix}@example.com");
    let user = app.signup(&email, "Reset User", "Reset Workspace").await;

    let reset = papertrail_server::auth::create_password_reset(&app.state.pool, &email)
        .await
        .unwrap()
        .expect("known email creates a reset token");

    let request = app.json_request(
        Method::POST,
        "/api/v1/auth/reset-password",
        None,
        Some(json!({
            "token": reset.token,
            "new_password": "a-new-password-42",
        })),
        None,
    );
    let (status, _, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));

    // The old session is revoked by the reset.
    let request = app.json_request(
        Method::GET,
        "/api/v1/auth/me",
        Some(&user.cookie),
        None,
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The token cannot be replayed.
    let request = app.json_request(
        Method::POST,
        "/api/v1/auth/reset-password",
        None,
        Some(json!({
            "token": reset.token,
            "new_password": "another-password-42",
        })),
        None,
    );
    let (status, _, _) = app.send(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let request = app.json_request(
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"email": email, "password": "a-new-password-42"})),
        None,
    );
    let (status, headers, body) = app.send(request).await;
    assert_eq!(status, StatusCode::OK, "{}", body_text(&body));
    assert!(session_cookie(&headers).contains("pt_session="));
}
