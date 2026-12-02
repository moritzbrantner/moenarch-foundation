//! Issue #171 candidate consumer: registry-shaped use of jobs-core 0.2.0, whose
//! public timestamps are `jiff::Timestamp` instead of `chrono::DateTime<Utc>`.

use jobs_core::{JobLogEntry, JobSpec, JobTracker};

fn main() {
    let tracker = JobTracker::new();
    let handle = tracker
        .create(JobSpec::new("job-1", "candidate").expect("spec"))
        .expect("create");
    handle.mark_running().expect("running");
    handle.context().info("working").expect("log");
    handle.mark_succeeded().expect("succeeded");

    let snapshot = tracker.snapshot(handle.id()).expect("snapshot").expect("present");
    let created: jiff::Timestamp = snapshot.created_at;
    assert!(snapshot.finished_at.expect("finished") >= created);

    // New values serialize as RFC 3339 UTC strings ending in `Z`.
    let json = serde_json::to_value(&snapshot).expect("serialize");
    let written = json["created_at"].as_str().expect("string timestamp");
    assert!(written.ends_with('Z'), "{written}");

    // Values written by the chrono-based 0.1 line still deserialize.
    let entry: JobLogEntry = serde_json::from_value(serde_json::json!({
        "timestamp": "2026-12-01T12:34:56.123456789Z",
        "level": "info",
        "message": "from 0.1",
    }))
    .expect("chrono-era timestamp");
    assert_eq!(entry.timestamp.subsec_nanosecond(), 123_456_789);

    println!("jobs-core 0.2.0 candidate consumer ok: created_at={written}");
}
