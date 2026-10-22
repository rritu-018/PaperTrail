use std::sync::atomic::{AtomicU64, Ordering};

// Lightweight, dependency-free Prometheus exposition. Counters are global for
// the process; queue depth and pool statistics are gathered per scrape.
pub static HTTP_REQUESTS: AtomicU64 = AtomicU64::new(0);
pub static HTTP_ERRORS: AtomicU64 = AtomicU64::new(0);
pub static HTTP_IN_FLIGHT: AtomicU64 = AtomicU64::new(0);
pub static RATE_LIMITED: AtomicU64 = AtomicU64::new(0);
pub static JOBS_CLAIMED: AtomicU64 = AtomicU64::new(0);
pub static JOBS_SUCCEEDED: AtomicU64 = AtomicU64::new(0);
pub static JOBS_FAILED: AtomicU64 = AtomicU64::new(0);
pub static JOBS_RECOVERED: AtomicU64 = AtomicU64::new(0);
pub static OCR_MS_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static OCR_RUNS: AtomicU64 = AtomicU64::new(0);
pub static AI_MS_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static AI_RUNS: AtomicU64 = AtomicU64::new(0);
pub static AI_FALLBACKS: AtomicU64 = AtomicU64::new(0);
pub static PROCESSING_MS_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static PROCESSING_RUNS: AtomicU64 = AtomicU64::new(0);
pub static EXPORT_MS_TOTAL: AtomicU64 = AtomicU64::new(0);
pub static EXPORTS_GENERATED: AtomicU64 = AtomicU64::new(0);

const BUCKETS_MS: [u64; 11] = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000];
static LATENCY_BUCKETS: [AtomicU64; 12] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static LATENCY_SUM_MS: AtomicU64 = AtomicU64::new(0);
static LATENCY_COUNT: AtomicU64 = AtomicU64::new(0);

pub fn observe_http_latency(ms: f64) {
    let ms_u = ms.max(0.0).round() as u64;
    let idx = BUCKETS_MS.iter().position(|b| ms_u <= *b).unwrap_or(11);
    LATENCY_BUCKETS[idx].fetch_add(1, Ordering::Relaxed);
    LATENCY_SUM_MS.fetch_add(ms_u, Ordering::Relaxed);
    LATENCY_COUNT.fetch_add(1, Ordering::Relaxed);
}

pub struct QueueSnapshot {
    pub queued: i64,
    pub running: i64,
    pub oldest_queued_seconds: f64,
}

pub fn render(
    snapshot: Option<&QueueSnapshot>,
    pool_size: u32,
    pool_idle: usize,
    pool_max: u32,
) -> String {
    let mut out = String::new();
    let counters = [
        ("papertrail_http_requests_total", &HTTP_REQUESTS),
        ("papertrail_http_errors_total", &HTTP_ERRORS),
        ("papertrail_http_in_flight", &HTTP_IN_FLIGHT),
        ("papertrail_rate_limited_total", &RATE_LIMITED),
        ("papertrail_jobs_claimed_total", &JOBS_CLAIMED),
        ("papertrail_jobs_succeeded_total", &JOBS_SUCCEEDED),
        ("papertrail_jobs_failed_total", &JOBS_FAILED),
        ("papertrail_jobs_recovered_total", &JOBS_RECOVERED),
        ("papertrail_ocr_ms_total", &OCR_MS_TOTAL),
        ("papertrail_ocr_runs_total", &OCR_RUNS),
        ("papertrail_ai_ms_total", &AI_MS_TOTAL),
        ("papertrail_ai_runs_total", &AI_RUNS),
        ("papertrail_ai_fallbacks_total", &AI_FALLBACKS),
        ("papertrail_processing_ms_total", &PROCESSING_MS_TOTAL),
        ("papertrail_processing_runs_total", &PROCESSING_RUNS),
        ("papertrail_export_ms_total", &EXPORT_MS_TOTAL),
        ("papertrail_exports_generated_total", &EXPORTS_GENERATED),
    ];
    for (name, counter) in counters {
        out.push_str(&format!(
            "# TYPE {name} counter\n{name} {}\n",
            counter.load(Ordering::Relaxed)
        ));
    }

    out.push_str("# TYPE papertrail_http_request_duration_ms histogram\n");
    let mut cumulative = 0u64;
    for (idx, bound) in BUCKETS_MS.iter().enumerate() {
        cumulative += LATENCY_BUCKETS[idx].load(Ordering::Relaxed);
        out.push_str(&format!(
            "papertrail_http_request_duration_ms_bucket{{le=\"{bound}\"}} {cumulative}\n"
        ));
    }
    cumulative += LATENCY_BUCKETS[11].load(Ordering::Relaxed);
    out.push_str(&format!(
        "papertrail_http_request_duration_ms_bucket{{le=\"+Inf\"}} {cumulative}\n\
         papertrail_http_request_duration_ms_sum {}\n\
         papertrail_http_request_duration_ms_count {}\n",
        LATENCY_SUM_MS.load(Ordering::Relaxed),
        LATENCY_COUNT.load(Ordering::Relaxed)
    ));

    out.push_str(&format!(
        "# TYPE papertrail_db_pool_size gauge\npapertrail_db_pool_size {pool_size}\n\
         # TYPE papertrail_db_pool_idle gauge\npapertrail_db_pool_idle {pool_idle}\n\
         # TYPE papertrail_db_pool_max gauge\npapertrail_db_pool_max {pool_max}\n"
    ));
    if let Some(s) = snapshot {
        out.push_str(&format!(
            "# TYPE papertrail_jobs_queued gauge\npapertrail_jobs_queued {}\n\
             # TYPE papertrail_jobs_running gauge\npapertrail_jobs_running {}\n\
             # TYPE papertrail_oldest_queued_job_age_seconds gauge\npapertrail_oldest_queued_job_age_seconds {:.1}\n",
            s.queued, s.running, s.oldest_queued_seconds
        ));
    }
    out
}
