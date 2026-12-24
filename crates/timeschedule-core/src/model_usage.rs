//! What the model calls used, added up from the `usage.jsonl` files the daily records
//! (`daily/<folder>/`) and the project records (`project/<folder>/<project ID>/`) keep.
//! It only reads: no lock is taken and nothing is written.
use crate::{
    daily_record::kst,
    vault_folder::{Folder, Open},
};
use chrono::{DateTime, Datelike, NaiveDate};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{self, BufRead},
    path::Path,
};

/// What a call was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Purpose {
    Daily,
    Project,
}

/// The calls of one model for one purpose, added up. The token counts are what Codex
/// reported; `cached` is part of `input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub purpose: Purpose,
    pub model: String,
    pub calls: u64,
    /// Calls that left no record: a failed call, a refused answer, a record that could
    /// not be written. What they used is counted.
    pub failed: u64,
    /// Calls Codex did not report every one of these token counts of.
    pub uncounted: u64,
    pub input: u64,
    pub cached: u64,
    pub output: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// The day of the first call, in Korean time.
    pub since: Option<NaiveDate>,
    /// The calls of the month asked for, daily records first, then by model name.
    pub month: Vec<Used>,
    /// Every call, in the same order.
    pub all: Vec<Used>,
    /// Lines, files and folders that could not be read, so are in no sum.
    pub unread: usize,
}

/// The values of a `usage.jsonl` line that are added up.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    at: String,
    model: String,
    outcome: String,
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
}

type Sums = BTreeMap<(Purpose, String), Used>;

/// A line of a log as its values and the Korean day of the call.
fn parse(line: &[u8]) -> Option<(NaiveDate, Line)> {
    let line: Line = serde_json::from_slice(line).ok()?;
    let at = DateTime::parse_from_rfc3339(&line.at).ok()?;
    Some((at.with_timezone(&kst()).date_naive(), line))
}

fn add(sums: &mut Sums, purpose: Purpose, line: &Line) {
    let used = sums
        .entry((purpose, line.model.clone()))
        .or_insert_with(|| Used {
            purpose,
            model: line.model.clone(),
            calls: 0,
            failed: 0,
            uncounted: 0,
            input: 0,
            cached: 0,
            output: 0,
        });
    let sum = |total: &mut u64, n: Option<u64>| *total = total.saturating_add(n.unwrap_or(0));
    used.calls += 1;
    used.failed += u64::from(line.outcome != "saved");
    let tokens = [
        line.input_tokens,
        line.cached_input_tokens,
        line.output_tokens,
    ];
    used.uncounted += u64::from(tokens.contains(&None));
    sum(&mut used.input, line.input_tokens);
    sum(&mut used.cached, line.cached_input_tokens);
    sum(&mut used.output, line.output_tokens);
}

/// Adds up every call logged in the store `vault`, and those of the Korean month `today`
/// is in.
pub fn read(vault: &Path, today: NaiveDate) -> Result<Report, String> {
    let failed = |e: io::Error| format!("사용량 기록을 읽지 못했습니다. {e}");
    let Some(store) = Folder::store(vault).map_err(failed)? else {
        return Ok(Report::default());
    };
    let (mut month, mut all) = (Sums::new(), Sums::new());
    let mut report = Report::default();
    for (purpose, top, depth) in [
        (Purpose::Daily, "daily", 1),
        (Purpose::Project, "project", 2),
    ] {
        let mut each = |day: NaiveDate, line: &Line| {
            report.since = Some(report.since.map_or(day, |first| first.min(day)));
            add(&mut all, purpose, line);
            if (day.year(), day.month()) == (today.year(), today.month()) {
                add(&mut month, purpose, line);
            }
        };
        let read = match store.find(top) {
            Ok(Some(top)) => logs_below(&top, depth, &mut each),
            Ok(None) => Ok(0),
            Err(e) => Err(e),
        };
        report.unread += read.unwrap_or(1);
    }
    report.month = month.into_values().collect();
    report.all = all.into_values().collect();
    Ok(report)
}

/// Gives `each` every line of the `usage.jsonl` files in the folders `depth` below `dir`,
/// and returns how many lines, files and folders could not be read. One that cannot be
/// read does not cost the others.
fn logs_below(
    dir: &Folder,
    depth: usize,
    each: &mut impl FnMut(NaiveDate, &Line),
) -> io::Result<usize> {
    let mut unread = 0;
    if depth == 0 {
        let log = match dir.open("usage.jsonl", Open::Read) {
            Ok(log) => log,
            // A folder made for a run that never asked the model.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        for line in io::BufReader::new(log).split(b'\n') {
            let line = line?;
            if line.trim_ascii().is_empty() {
                continue;
            }
            match parse(&line) {
                Some((day, line)) => each(day, &line),
                None => unread += 1,
            }
        }
        return Ok(unread);
    }
    for name in dir.names()? {
        let read = match dir.find(&name) {
            Ok(Some(sub)) => logs_below(&sub, depth - 1, each),
            // Gone since it was listed, or a file someone put beside the folders.
            Ok(None) => Ok(0),
            Err(e) if e.kind() == io::ErrorKind::NotADirectory => Ok(0),
            Err(e) => Err(e),
        };
        unread += read.unwrap_or(1);
    }
    Ok(unread)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};

    struct Vault(PathBuf);
    impl Vault {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("timeschedule-usage-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn log(&self, folder: &str, text: &str) {
            let dir = self.0.join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("usage.jsonl"), text).unwrap();
        }
    }
    impl Drop for Vault {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn line(at: &str, model: &str, outcome: &str, tokens: [Option<u64>; 3]) -> String {
        format!(
            "{}\n",
            serde_json::json!({"at": at, "date": "2026-11-20", "model": model, "effort": "medium",
                "promptVersion": 4, "outcome": outcome, "revision": 1, "inputTokens": tokens[0],
                "cachedInputTokens": tokens[1], "outputTokens": tokens[2],
                "reasoningOutputTokens": 1, "seconds": 1.0, "message": null})
        )
    }

    fn used(purpose: Purpose, model: &str, counts: [u64; 6]) -> Used {
        let [calls, failed, uncounted, input, cached, output] = counts;
        Used {
            purpose,
            model: model.into(),
            calls,
            failed,
            uncounted,
            input,
            cached,
            output,
        }
    }

    #[test]
    fn calls_are_added_up_by_purpose_and_model_and_by_the_korean_month() {
        let v = Vault::new();
        let n = Some;
        // 15:00 UTC on 11월 30일 is midnight of 12월 1일 in Korea.
        v.log(
            "daily/a-1",
            &(line(
                "2026-11-30T14:59:59Z",
                "terra",
                "saved",
                [n(100), n(10), n(1)],
            ) + &line(
                "2026-11-30T15:00:00Z",
                "terra",
                "refused",
                [n(200), n(0), n(2)],
            ) + &line("2026-12-02T00:00:00Z", "astra", "saved", [n(5), n(0), n(5)])),
        );
        v.log(
            "daily/b-2",
            &line(
                "2026-11-24T01:00:00Z",
                "terra",
                "call_failed",
                [None, None, None],
            ),
        );
        v.log(
            "project/a-1/id-1",
            &line(
                "2026-12-03T00:00:00Z",
                "astra",
                "saved",
                [n(1000), n(0), n(50)],
            ),
        );
        let report = read(&v.0, day("2026-12-24")).unwrap();
        assert_eq!(report.since, Some(day("2026-11-24")));
        assert_eq!(report.unread, 0);
        assert_eq!(
            report.all,
            [
                used(Purpose::Daily, "astra", [1, 0, 0, 5, 0, 5]),
                used(Purpose::Daily, "terra", [3, 2, 1, 300, 10, 3]),
                used(Purpose::Project, "astra", [1, 0, 0, 1000, 0, 50]),
            ]
        );
        assert_eq!(
            report.month,
            [
                used(Purpose::Daily, "astra", [1, 0, 0, 5, 0, 5]),
                used(Purpose::Daily, "terra", [1, 1, 0, 200, 0, 2]),
                used(Purpose::Project, "astra", [1, 0, 0, 1000, 0, 50]),
            ]
        );
        // The same month of another year is another month.
        let later = read(&v.0, day("2027-12-24")).unwrap();
        assert!(later.month.is_empty());
        assert_eq!(later.all, report.all);
    }

    #[test]
    fn a_line_that_cannot_be_read_is_counted_and_costs_only_itself() {
        let v = Vault::new();
        let good = line(
            "2026-12-01T00:00:00Z",
            "terra",
            "saved",
            [Some(7), None, Some(3)],
        );
        // A line cut short by a run that ended, a line of bytes that are no text, a line
        // without the time, an empty line.
        let mut text = b"{\"at\":\"2026-12-01T0\n\xff\xfe\n{\"model\":\"terra\"}\n\n".to_vec();
        text.extend(good.as_bytes());
        let dir = v.0.join("daily/a-1");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("usage.jsonl"), text).unwrap();
        // A folder without calls, a file beside the folders, and a folder in place of a log.
        fs::create_dir_all(v.0.join("daily/no-calls")).unwrap();
        fs::write(v.0.join("daily/desktop.ini"), "x").unwrap();
        fs::create_dir_all(v.0.join("daily/odd/usage.jsonl")).unwrap();
        let report = read(&v.0, day("2026-12-24")).unwrap();
        assert_eq!(
            report.all,
            // Codex said nothing of the cache: not known, which is not 0.
            [used(Purpose::Daily, "terra", [1, 0, 1, 7, 0, 3])]
        );
        assert_eq!(report.unread, 4);
    }

    #[test]
    fn a_store_without_calls_is_an_empty_report_and_nothing_is_made_in_it() {
        let v = Vault::new();
        assert_eq!(read(&v.0, day("2026-12-24")), Ok(Report::default()));
        assert_eq!(fs::read_dir(&v.0).unwrap().count(), 0);
        let missing = v.0.join("missing");
        assert_eq!(read(&missing, day("2026-12-24")), Ok(Report::default()));
        assert!(!missing.exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_that_is_a_link_is_not_followed() {
        let v = Vault::new();
        let outside = Vault::new();
        outside.log(
            "x",
            &line(
                "2026-12-01T00:00:00Z",
                "terra",
                "saved",
                [Some(7), None, Some(3)],
            ),
        );
        fs::create_dir_all(v.0.join("daily")).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(v.0.join("daily").join("linked"))
            .arg(outside.0.join("x"))
            .output()
            .unwrap();
        assert!(made.status.success());
        let report = read(&v.0, day("2026-12-24")).unwrap();
        assert!(report.all.is_empty());
        assert_eq!(report.unread, 1);
        // Nor is the folder of a whole kind of record, and the other kind still counts.
        v.log(
            "project/a-1/id-1",
            &line(
                "2026-12-01T00:00:00Z",
                "astra",
                "saved",
                [Some(7), Some(0), Some(3)],
            ),
        );
        fs::remove_dir(v.0.join("daily").join("linked")).unwrap();
        fs::remove_dir(v.0.join("daily")).unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(v.0.join("daily"))
            .arg(&outside.0)
            .output()
            .unwrap();
        assert!(made.status.success());
        let report = read(&v.0, day("2026-12-24")).unwrap();
        assert_eq!(
            report.all,
            [used(Purpose::Project, "astra", [1, 0, 0, 7, 0, 3])]
        );
        assert_eq!(report.unread, 1);
    }

    #[test]
    fn the_lines_the_record_runs_write_are_the_lines_read_here() {
        use crate::{
            daily_record::{record, Block, DayTranscript, Source, Speaker},
            terra::{Failed, Reply, Usage},
        };
        let v = Vault::new();
        let transcript = DayTranscript {
            project_id: "p".into(),
            title: "작업".into(),
            repo_key: "c:/work".into(),
            folder: "work".into(),
            date: day("2026-11-20"),
            sources: vec![Source {
                tag: "S1".into(),
                files: vec!["f".into()],
                tool: "claude".into(),
                client: "x".into(),
                session: "s".into(),
                agent_run: false,
            }],
            blocks: vec![Block {
                number: 1,
                speaker: Speaker::Human,
                picked: None,
                source: 0,
                file: 0,
                line: 1,
                at: DateTime::parse_from_rfc3339("2026-11-20T01:00:00+09:00").unwrap(),
                text: "하자".into(),
                clipped: false,
            }],
            warnings: Vec::new(),
            latest_archived: None,
        };
        let usage = Usage {
            input_tokens: Some(30),
            cached_input_tokens: Some(4),
            output_tokens: Some(5),
            reasoning_output_tokens: None,
        };
        let answer = r#"{"overview":{"text":"하루","evidence":[1]},"development":[],"troubleshooting":[],"nextSteps":[],"decisions":[]}"#;
        record::summarize(&v.0, &transcript, "one", "medium", |_, _| {
            Err(Failed::new("안 됨"))
        })
        .unwrap_err();
        record::summarize(&v.0, &transcript, "one", "medium", |_, _| {
            Ok(Reply {
                text: answer.into(),
                usage: usage.clone(),
                seconds: 1.0,
            })
        })
        .unwrap();
        let today = chrono::Utc::now().with_timezone(&kst()).date_naive();
        let report = read(&v.0, today).unwrap();
        assert_eq!(report.unread, 0);
        assert_eq!(
            report.all,
            [used(Purpose::Daily, "one", [2, 1, 1, 30, 4, 5])]
        );
        assert_eq!(report.month, report.all);
    }
}
