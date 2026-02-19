use std::path::Path;
use std::time::SystemTime;

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ProjectInfo {
    pub path: String,
    pub name: String,
    pub cost: f64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub sessions: Vec<TranscriptInfo>,
}

impl ProjectInfo {
    pub fn latest_activity(&self) -> SystemTime {
        self.sessions
            .iter()
            .map(|s| s.modified)
            .max()
            .unwrap_or(SystemTime::UNIX_EPOCH)
    }
}

#[derive(Debug, Clone)]
pub struct TranscriptInfo {
    pub session_id: String,
    pub size_bytes: u64,
    pub modified: SystemTime,
    pub first_message: String,
}

pub fn load_projects(user_claude_json: &Value) -> Vec<ProjectInfo> {
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return Vec::new(),
    };
    let projects_dir = home.join(".claude").join("projects");

    let mut projects = Vec::new();

    if let Some(projects_map) = user_claude_json.get("projects").and_then(|v| v.as_object()) {
        for (path, stats) in projects_map {
            let name = Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());

            let cost = stats
                .get("lastCost")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let lines_added = stats
                .get("lastLinesAdded")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let lines_removed = stats
                .get("lastLinesRemoved")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let encoded = path.replace('/', "-").replace(' ', "-").replace('_', "-");
            let project_transcript_dir = projects_dir.join(&encoded);
            let sessions = scan_transcripts(&project_transcript_dir);

            projects.push(ProjectInfo {
                path: path.clone(),
                name,
                cost,
                lines_added,
                lines_removed,
                sessions,
            });
        }
    }

    // Default sort by cost descending
    projects.sort_by(|a, b| {
        b.cost
            .partial_cmp(&a.cost)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    projects
}

fn scan_transcripts(dir: &Path) -> Vec<TranscriptInfo> {
    let mut transcripts = Vec::new();

    if !dir.exists() {
        return transcripts;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return transcripts;
    };

    // Collect all entries first so we can check for sibling .jsonl files
    let entries: Vec<_> = entries.flatten().collect();

    // Build a set of session IDs that have .jsonl files
    let mut jsonl_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    for entry in &entries {
        let path = entry.path();
        if !path.is_dir() && path.extension().is_some_and(|e| e == "jsonl") {
            if let Some(stem) = path.file_stem() {
                jsonl_ids.insert(stem.to_string_lossy().to_string());
            }
        }
    }

    for entry in &entries {
        let path = entry.path();

        if path.is_dir() {
            let dir_name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            // Skip non-session dirs (memory, etc.) and dirs that have a sibling .jsonl
            if dir_name == "memory" || jsonl_ids.contains(&dir_name) {
                continue;
            }

            // UUID directory without a sibling .jsonl — count as a session
            let metadata = std::fs::metadata(&path).ok();
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);

            // Try to find a first message from subagent transcripts
            let first_message = find_first_message_in_session_dir(&path);

            transcripts.push(TranscriptInfo {
                session_id: dir_name,
                size_bytes: 0,
                modified,
                first_message,
            });
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            let session_id = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();

            let metadata = std::fs::metadata(&path).ok();
            let size_bytes = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = metadata
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);

            let first_message = extract_first_message(&path);

            transcripts.push(TranscriptInfo {
                session_id,
                size_bytes,
                modified,
                first_message,
            });
        }
    }

    // Sort by modified time, most recent first
    transcripts.sort_by(|a, b| b.modified.cmp(&a.modified));

    transcripts
}

/// For session directories without a top-level .jsonl, try to extract a first message
/// from subagent transcripts.
fn find_first_message_in_session_dir(dir: &Path) -> String {
    let subagents = dir.join("subagents");
    if !subagents.exists() {
        return String::new();
    }

    let Ok(entries) = std::fs::read_dir(&subagents) else {
        return String::new();
    };

    // Find the oldest subagent .jsonl (likely the first task)
    let mut oldest: Option<(SystemTime, std::path::PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "jsonl") {
            let modified = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            if oldest.as_ref().is_none_or(|(t, _)| modified < *t) {
                oldest = Some((modified, path));
            }
        }
    }

    if let Some((_, path)) = oldest {
        extract_first_message(&path)
    } else {
        String::new()
    }
}

fn extract_first_message(path: &Path) -> String {
    use std::io::{BufRead, BufReader};

    let Ok(file) = std::fs::File::open(path) else {
        return String::new();
    };

    let reader = BufReader::new(file);

    // Read only the first ~50 lines to find the first user message
    for line in reader.lines().take(50) {
        let Ok(line) = line else { continue };
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };

        // Skip file-history-snapshot entries
        if val.get("type").and_then(|v| v.as_str()) == Some("file-history-snapshot") {
            continue;
        }

        let is_user_type = val.get("type").and_then(|v| v.as_str()) == Some("user");
        let is_user_role = val
            .get("message")
            .and_then(|m| m.get("role"))
            .and_then(|r| r.as_str())
            == Some("user");

        if is_user_type || is_user_role {
            if let Some(content) = val.get("message").and_then(|m| m.get("content")) {
                let text = extract_text_content(content);
                if !text.is_empty() {
                    return truncate_str(&text, 100);
                }
            }
        }
    }

    String::new()
}

fn extract_text_content(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(arr) => {
            for item in arr {
                if item.get("type").and_then(|t| t.as_str()) == Some("text") {
                    if let Some(text) = item.get("text").and_then(|t| t.as_str()) {
                        return text.to_string();
                    }
                }
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim().replace('\n', " ");
    if trimmed.chars().count() > max_chars {
        let truncated: String = trimmed.chars().take(max_chars - 3).collect();
        format!("{truncated}...")
    } else {
        trimmed
    }
}

pub fn format_date(time: SystemTime) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let secs = time
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut days = (secs / 86400) as i32;
    let mut year = 1970i32;

    loop {
        let ydays = if is_leap_year(year) { 366 } else { 365 };
        if days < ydays {
            break;
        }
        days -= ydays;
        year += 1;
    }

    let month_days = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut month = 0;
    for (i, &dim) in month_days.iter().enumerate() {
        if days < dim {
            month = i;
            break;
        }
        days -= dim;
    }

    format!("{} {:02}", MONTHS[month], days + 1)
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{}M", bytes / 1_000_000)
    } else if bytes >= 1_000 {
        format!("{}K", bytes / 1_000)
    } else {
        format!("{}B", bytes)
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_load_projects_from_json() {
        let json = json!({
            "projects": {
                "/Users/test/myproject": {
                    "lastCost": 42.50,
                    "lastLinesAdded": 100,
                    "lastLinesRemoved": 20
                },
                "/Users/test/other": {
                    "lastCost": 10.00,
                    "lastLinesAdded": 50,
                    "lastLinesRemoved": 5
                }
            }
        });

        let projects = load_projects(&json);
        assert_eq!(projects.len(), 2);
        // Should be sorted by cost descending
        assert_eq!(projects[0].name, "myproject");
        assert_eq!(projects[0].cost, 42.50);
        assert_eq!(projects[0].lines_added, 100);
        assert_eq!(projects[1].name, "other");
    }

    #[test]
    fn test_load_projects_empty() {
        let json = json!({});
        let projects = load_projects(&json);
        assert!(projects.is_empty());
    }

    #[test]
    fn test_extract_text_content_string() {
        let content = json!("hello world");
        assert_eq!(extract_text_content(&content), "hello world");
    }

    #[test]
    fn test_extract_text_content_array() {
        let content = json!([
            {"type": "text", "text": "hello from array"}
        ]);
        assert_eq!(extract_text_content(&content), "hello from array");
    }

    #[test]
    fn test_truncate_str_short() {
        assert_eq!(truncate_str("short", 100), "short");
    }

    #[test]
    fn test_truncate_str_long() {
        let long = "a".repeat(200);
        let result = truncate_str(&long, 100);
        assert!(result.ends_with("..."));
        assert_eq!(result.chars().count(), 100);
    }

    #[test]
    fn test_truncate_str_newlines() {
        assert_eq!(truncate_str("hello\nworld", 100), "hello world");
    }

    #[test]
    fn test_format_date() {
        // 2026-02-14 00:00:00 UTC
        // Days from epoch to 2026-01-01: 56*365 + 14 leap days = 20454
        // Feb 14 = day 44 of year (31 Jan + 13 more 0-indexed)
        // Total: 20454 + 44 = 20498 days = 1771027200 seconds
        let secs = 1_771_027_200u64;
        let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        assert_eq!(format_date(time), "Feb 14");
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(500), "500B");
        assert_eq!(format_size(1500), "1K");
        assert_eq!(format_size(2_500_000), "2M");
    }

    #[test]
    fn test_extract_first_message_from_jsonl() {
        use std::io::Write;

        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("test.jsonl");
        let mut f = std::fs::File::create(&file_path).unwrap();
        writeln!(
            f,
            r#"{{"type":"file-history-snapshot","data":{{}}}}"#
        )
        .unwrap();
        writeln!(
            f,
            r#"{{"type":"user","message":{{"role":"user","content":"Hello world this is a test"}}}}"#
        )
        .unwrap();

        let msg = extract_first_message(&file_path);
        assert_eq!(msg, "Hello world this is a test");
    }
}
