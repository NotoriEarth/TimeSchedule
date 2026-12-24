use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};

pub const MODEL: &str = "gpt-6.1-terra";

/// Whether `id` can be given to Codex as a model name: letters, digits and `. _ : / -`,
/// starting with a letter or digit so it is never read as an option. Not whether there
/// is such a model.
pub fn is_model_id(id: &str) -> bool {
    id.len() <= 100
        && id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:/-".contains(c))
}

fn executable() -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "codex.exe" } else { "codex" };
    if let Some(path) = env::var_os("PATH").and_then(|paths| {
        env::split_paths(&paths)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
    }) {
        return Ok(path);
    }
    // A GUI launched from Explorer may not inherit the desktop CLI's versioned PATH.
    #[cfg(windows)]
    if let Some(root) = env::var_os("LOCALAPPDATA") {
        let bin = PathBuf::from(root).join("OpenAI/Codex/bin");
        if let Ok(entries) = fs::read_dir(bin) {
            let latest = entries
                .flatten()
                .map(|entry| entry.path().join(name))
                .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
                .max();
            if let Some((_, path)) = latest {
                return Ok(path);
            }
        }
    }
    Err("Codex CLI를 찾을 수 없습니다. Codex를 설치하고 로그인해 주세요.".into())
}

/// The Codex CLI, to be run without a console window.
fn codex() -> Result<Command, String> {
    #[allow(unused_mut)]
    let mut cmd = Command::new(executable()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    Ok(cmd)
}

/// A model Codex offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// What `Call::model` takes, such as `gpt-6.1-terra`.
    pub id: String,
    /// What Codex calls it, such as `GPT-6.1 Terra`.
    pub name: String,
}

/// How long the list of models is waited for. It takes about two seconds.
const MODELS_TIMEOUT: Duration = Duration::from_secs(20);
/// Bytes of the list accepted. It was 0.9 MB with Codex 0.180: each model comes with its
/// instructions.
const MODELS_LIMIT: u64 = 16 << 20;

/// The models the installed Codex offers the logged-in account, in Codex's order. Codex
/// may ask its service for the list, but no model is called.
///
/// `codex debug models` is a debugging command, so its output may change: whoever asks
/// needs something to show without it.
pub fn models() -> Result<Vec<Model>, String> {
    let mut cmd = codex()?;
    // Not the folder the app was started in: a project there may have its own settings.
    cmd.current_dir(env::temp_dir()).args(["debug", "models"]);
    listed(&output_of(cmd, MODELS_TIMEOUT, MODELS_LIMIT)?)
}

/// The models of Codex's catalog that it lists for choosing.
fn listed(catalog: &[u8]) -> Result<Vec<Model>, String> {
    #[derive(Deserialize)]
    struct Catalog {
        models: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        slug: String,
        display_name: Option<String>,
        visibility: Option<String>,
    }
    let catalog: Catalog = serde_json::from_slice(catalog)
        .map_err(|e| format!("Codex의 모델 목록을 읽지 못했습니다. {e}"))?;
    let models: Vec<Model> = catalog
        .models
        .into_iter()
        .filter(|m| m.visibility.as_deref() == Some("list") && is_model_id(&m.slug))
        .map(|m| Model {
            name: m.display_name.unwrap_or_else(|| m.slug.clone()),
            id: m.slug,
        })
        .collect();
    if models.is_empty() {
        return Err("Codex의 모델 목록이 비어 있습니다.".into());
    }
    Ok(models)
}

/// What `cmd` prints, up to `limit` bytes, when it ends well within `timeout`. As in
/// `drive`, a reading thread whose pipe a process `cmd` started still holds is left
/// behind until that process ends.
fn output_of(mut cmd: Command, timeout: Duration, limit: u64) -> Result<Vec<u8>, String> {
    let deadline = Instant::now() + timeout;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Codex CLI를 시작하지 못했습니다. {e}"))?;
    let output = child.stdout.take().expect("piped stdout");
    let (done, read) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = output.take(limit + 1).read_to_end(&mut bytes);
        let _ = done.send(result.map(|_| bytes));
    });
    match wait(&mut child, deadline) {
        Err(e) => return Err(format!("Codex 실행 상태를 확인할 수 없습니다. {e}")),
        Ok(None) => {
            return Err(format!(
                "Codex가 {}초 안에 답하지 않았습니다.",
                timeout.as_secs()
            ))
        }
        Ok(Some(status)) if !status.success() => {
            return Err(format!("Codex가 오류로 끝났습니다({status})."))
        }
        Ok(Some(_)) => {}
    }
    match read.recv_timeout(PIPE_GRACE) {
        Ok(Ok(bytes)) if bytes.len() as u64 <= limit => Ok(bytes),
        Ok(Ok(_)) => Err("Codex의 답이 너무 큽니다.".into()),
        Ok(Err(e)) => Err(format!("Codex의 답을 읽지 못했습니다. {e}")),
        Err(_) => Err("Codex의 답이 끝나지 않았습니다.".into()),
    }
}

/// How `child` ended, or `None` when it was still running at `deadline`. It is stopped
/// then, and when its state cannot be read.
fn wait(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(Some(status)),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            ended => {
                let _ = child.kill();
                let _ = child.wait();
                return ended;
            }
        }
    }
}

/// One model call through `codex exec`.
pub struct Call<'a> {
    pub model: &'a str,
    /// `model_reasoning_effort`: `low`, `medium` or `high`.
    pub effort: &'a str,
    /// A JSON Schema the answer must follow (`--output-schema`).
    pub schema: &'a serde_json::Value,
    /// Bounds the whole call: the CLI, and the wait for its pipes after it ends.
    pub timeout: Duration,
    /// Bytes of answer accepted.
    pub answer_limit: u64,
}

/// What Codex reported the call used (`turn.completed`). A counter Codex did not
/// report is `None`, which is not the same as a reported 0.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub reasoning_output_tokens: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub usage: Usage,
    pub seconds: f64,
}

/// A call that gave no usable answer. It still says how long it took and what it
/// used, as far as Codex reported before it failed.
#[derive(Debug, Clone)]
pub struct Failed {
    pub message: String,
    pub usage: Usage,
    pub seconds: f64,
    /// The CLI was started with the prompt, so the model may have been asked. A
    /// failure before that (no executable, a temporary folder that could not be made)
    /// used nothing.
    pub sent: bool,
}

impl Failed {
    /// A failure with no usage known.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            usage: Usage::default(),
            seconds: 0.0,
            sent: true,
        }
    }
}

/// Bytes kept of one line of Codex's `--json` output. A `turn.completed` line is a few
/// hundred bytes; a longer line is an event that holds text, and is not kept.
const EVENT_LINE_LIMIT: usize = 64 * 1024;
/// How long the pipes are waited for after the CLI ends. They end with it unless a
/// process it started still holds them.
const PIPE_GRACE: Duration = Duration::from_secs(2);

/// What Codex's `--json` output has said so far.
#[derive(Debug, Clone, Default)]
struct Seen {
    /// Of the last `turn.completed`.
    usage: Usage,
    /// The last turn failed (`turn.failed`), and why. An `error` event is not one: Codex
    /// also prints it for a request it then tries again.
    failure: Option<String>,
}

/// Reads Codex's `--json` output as it comes, keeping what `Seen` holds and at most
/// `EVENT_LINE_LIMIT` bytes of the line being read.
#[derive(Default)]
struct Events {
    line: Vec<u8>,
    /// The line being read is over the limit: the rest of it is skipped.
    over: bool,
    seen: Seen,
}

impl Events {
    fn feed(&mut self, mut chunk: &[u8]) {
        while !chunk.is_empty() {
            let end = chunk.iter().position(|b| *b == b'\n');
            let part = &chunk[..end.unwrap_or(chunk.len())];
            if !self.over {
                if self.line.len() + part.len() > EVENT_LINE_LIMIT {
                    self.over = true;
                    self.line.clear();
                } else {
                    self.line.extend_from_slice(part);
                }
            }
            let Some(end) = end else { break };
            self.end_line();
            chunk = &chunk[end + 1..];
        }
    }

    fn end_line(&mut self) {
        if !self.over {
            if let Ok(event) = serde_json::from_slice::<serde_json::Value>(&self.line) {
                if event["type"] == "turn.completed" {
                    let n = |key: &str| event["usage"][key].as_u64();
                    self.seen = Seen {
                        usage: Usage {
                            input_tokens: n("input_tokens"),
                            cached_input_tokens: n("cached_input_tokens"),
                            output_tokens: n("output_tokens"),
                            reasoning_output_tokens: n("reasoning_output_tokens"),
                        },
                        failure: None,
                    };
                } else if event["type"] == "turn.failed" {
                    let why = event["error"]["message"].as_str().and_then(reason);
                    self.seen.failure = Some(why.unwrap_or("이유를 적지 않았습니다.".into()));
                }
            }
        }
        self.line.clear();
        self.over = false;
    }
}

/// The sentence of a `turn.failed` message, on one line. The service's own answer can
/// come through as JSON, `{"detail": …}` or `{"error": {"message": …}}`: the sentence
/// inside is taken.
fn reason(message: &str) -> Option<String> {
    let answer: serde_json::Value = serde_json::from_str(message).unwrap_or_default();
    let sentence = answer["detail"]
        .as_str()
        .or_else(|| answer["error"]["message"].as_str())
        .unwrap_or(message);
    let line = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let line: String = line.chars().take(300).collect();
    (!line.is_empty()).then_some(line)
}

/// Sends `prompt` to the model with tools, web search, plugins and MCP off, in an
/// empty temporary folder and a read-only sandbox, and returns its last message.
pub fn run(prompt: &str, call: &Call) -> Result<Reply, Failed> {
    let started = Instant::now();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let sent = std::sync::atomic::AtomicBool::new(false);
    let result = exec(prompt, call, &seen, &sent);
    let usage = seen.lock().map(|s| s.usage.clone()).unwrap_or_default();
    let seconds = started.elapsed().as_secs_f64();
    match result {
        Ok(text) => Ok(Reply {
            text,
            usage,
            seconds,
        }),
        Err(message) => Err(Failed {
            message,
            usage,
            seconds,
            sent: sent.load(std::sync::atomic::Ordering::Relaxed),
        }),
    }
}

fn exec(
    prompt: &str,
    call: &Call,
    seen: &Arc<Mutex<Seen>>,
    sent: &std::sync::atomic::AtomicBool,
) -> Result<String, String> {
    let mut cmd = codex()?;
    let dir = env::temp_dir().join(format!("timeschedule-terra-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let answer = dir.join("answer.json");
    let result = (|| {
        let effort = format!("model_reasoning_effort=\"{}\"", call.effort);
        cmd.current_dir(&dir).args([
            "exec",
            "--json",
            "--ignore-user-config",
            "--ephemeral",
            "--skip-git-repo-check",
            "--sandbox",
            "read-only",
            "-m",
            call.model,
            "-c",
            &effort,
            "-c",
            "web_search=\"disabled\"",
            "-c",
            "mcp_servers={}",
            "--disable",
            "shell_tool",
            "--disable",
            "plugins",
            "--disable",
            "apps",
            "--disable",
            "multi_agent",
        ]);
        let schema = dir.join("schema.json");
        fs::write(&schema, call.schema.to_string()).map_err(|e| e.to_string())?;
        cmd.arg("--output-schema").arg(schema);
        cmd.arg("--output-last-message").arg(&answer).arg("-");
        drive(cmd, prompt, call.model, call.timeout, seen, sent)?;
        read_answer(&answer, call.answer_limit)
    })();
    let _ = fs::remove_dir_all(dir);
    result
}

/// Runs `cmd` with `prompt` on its stdin, reads its stdout into `seen`, and returns
/// within `timeout` and a moment.
/// Threads of their own serve the pipes, so this can time out even if the program
/// never reads stdin or fills stdout. A thread whose pipe is still held by a process
/// the program started is left behind: it ends when that process does.
fn drive(
    mut cmd: Command,
    prompt: &str,
    name: &str,
    timeout: Duration,
    seen: &Arc<Mutex<Seen>>,
    sent: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Codex CLI를 시작하지 못했습니다. {e}"))?;
    sent.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut input = child.stdin.take().expect("piped stdin");
    let bytes = prompt.as_bytes().to_owned();
    let (wrote, written) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = wrote.send(input.write_all(&bytes));
    });
    let mut output = child.stdout.take().expect("piped stdout");
    let (done, drained) = mpsc::channel();
    let shared = Arc::clone(seen);
    std::thread::spawn(move || {
        let mut events = Events::default();
        let mut chunk = [0_u8; 8192];
        loop {
            let read = output.read(&mut chunk).unwrap_or(0);
            // The last line may come without a line end.
            events.feed(if read == 0 { b"\n" } else { &chunk[..read] });
            if let Ok(mut seen) = shared.lock() {
                seen.clone_from(&events.seen);
            }
            if read == 0 {
                break;
            }
        }
        let _ = done.send(());
    });
    let status = match wait(&mut child, deadline) {
        Ok(Some(status)) => status,
        Ok(None) => {
            return Err(format!(
                "{name} 응답 대기 시간({}초)을 초과했습니다.",
                timeout.as_secs()
            ))
        }
        Err(e) => return Err(format!("Codex 실행 상태를 확인할 수 없습니다. {e}")),
    };
    let until = deadline.min(Instant::now() + PIPE_GRACE);
    let left = || until.saturating_duration_since(Instant::now());
    // What was read so far stands whether or not the output ends in time.
    let _ = drained.recv_timeout(left());
    // Codex can end a failed turn with a success status too.
    if let Some(why) = seen.lock().ok().and_then(|s| s.failure.clone()) {
        return Err(format!("{name} 호출 실패. Codex의 답: {why}"));
    }
    if !status.success() {
        return Err(format!(
            "{name} 호출 실패({status}). Codex CLI 버전, 로그인 및 네트워크를 확인해 주세요."
        ));
    }
    match written.recv_timeout(left()) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(format!("Codex 입력 전달 실패. {e}")),
        Err(_) => Err("Codex 입력 전달이 끝나지 않았습니다.".into()),
    }
}

fn read_answer(path: &Path, limit: u64) -> Result<String, String> {
    let mut body = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_string(&mut body))
        .map_err(|e| format!("모델 응답을 읽지 못했습니다. {e}"))?;
    if body.len() as u64 > limit {
        return Err("모델 응답 크기를 초과했습니다.".into());
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fed(chunks: &[&[u8]]) -> Events {
        let mut events = Events::default();
        for chunk in chunks {
            events.feed(chunk);
        }
        events
    }

    #[test]
    fn a_program_that_does_not_start_was_sent_nothing() {
        let sent = std::sync::atomic::AtomicBool::new(false);
        let missing = Command::new("timeschedule-no-such-program");
        let result = drive(
            missing,
            "prompt",
            "test",
            Duration::from_secs(5),
            &Default::default(),
            &sent,
        );
        assert!(result.unwrap_err().contains("시작하지 못했습니다"));
        assert!(!sent.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn usage_is_read_from_the_last_completed_turn() {
        let events = concat!(
            "{\"type\":\"thread.started\"}\n",
            "not json\n",
            "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":1,\"output_tokens\":2}}\n",
            "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":11485,\"cached_input_tokens\":8960,\"output_tokens\":19,\"reasoning_output_tokens\":3}}\n",
        );
        // The same whether it comes whole or a few bytes at a time.
        let pieces: Vec<&[u8]> = events.as_bytes().chunks(7).collect();
        for chunks in [vec![events.as_bytes()], pieces] {
            assert_eq!(
                fed(&chunks).seen.usage,
                Usage {
                    input_tokens: Some(11485),
                    cached_input_tokens: Some(8960),
                    output_tokens: Some(19),
                    reasoning_output_tokens: Some(3),
                }
            );
        }
        assert_eq!(
            fed(&[b"{\"type\":\"turn.started\"}\n"]).seen.usage,
            Usage::default()
        );
    }

    // The two lines are what Codex 0.180 printed for a server that answered HTTP 400 and
    // 404 to a model name it does not know.
    #[test]
    fn a_failed_turn_says_why_in_the_words_of_the_service() {
        let of = |line: &str| fed(&[line.as_bytes(), b"\n"]).seen.failure;
        assert_eq!(
            of(r#"{"type":"turn.failed","error":{"message":"{\"detail\":\"The 'no-such-model' model is not supported when using Codex with a ChatGPT account.\"}"}}"#).as_deref(),
            Some("The 'no-such-model' model is not supported when using Codex with a ChatGPT account.")
        );
        assert_eq!(
            of(r#"{"type":"turn.failed","error":{"message":"The requested model\n 'no-such-model' does not exist."}}"#).as_deref(),
            Some("The requested model 'no-such-model' does not exist.")
        );
        assert_eq!(
            of(r#"{"type":"turn.failed","error":{"message":"{\"error\":{\"message\":\"한도를 넘었습니다\"}}"}}"#).as_deref(),
            Some("한도를 넘었습니다")
        );
        // Codex prints this for a request it tries again, too.
        assert_eq!(
            of(r#"{"type":"error","message":"Reconnecting... 1/1"}"#),
            None
        );
        // A failure without a reason is still one.
        for silent in [
            r#"{"type":"turn.failed","error":{}}"#,
            r#"{"type":"turn.failed","error":{"message":" "}}"#,
        ] {
            assert_eq!(of(silent).as_deref(), Some("이유를 적지 않았습니다."));
        }
        // A turn that completed after one that failed did not fail.
        let failed = b"{\"type\":\"turn.failed\",\"error\":{\"message\":\"busy\"}}\n";
        let completed = b"{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":1}}\n";
        assert_eq!(fed(&[failed, completed]).seen.failure, None);
        assert_eq!(
            fed(&[completed, failed]).seen.failure.as_deref(),
            Some("busy")
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_turn_is_an_error_with_its_reason_whatever_the_exit_code() {
        for (code, line_end) in [("0", "\n"), ("1", "\n"), ("0", "")] {
            let dir = env::temp_dir().join(format!("timeschedule-failed-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&dir).unwrap();
            let events = dir.join("events.jsonl");
            fs::write(
                &events,
                format!(
                    "{{\"type\":\"turn.failed\",\"error\":{{\"message\":\"no such model\"}}}}{line_end}"
                ),
            )
            .unwrap();
            let mut cmd = Command::new("cmd");
            cmd.current_dir(&dir)
                .args(["/C", "type", "events.jsonl", "&", "exit", code]);
            let result = drive(
                cmd,
                "",
                "gpt-x",
                Duration::from_secs(30),
                &Default::default(),
                &Default::default(),
            );
            fs::remove_dir_all(&dir).unwrap();
            assert_eq!(
                result,
                Err("gpt-x 호출 실패. Codex의 답: no such model".into())
            );
        }
    }

    #[test]
    fn only_the_models_codex_lists_are_offered_in_its_order() {
        let catalog = br#"{"models":[
            {"slug":"gpt-b","display_name":"GPT B","visibility":"list","priority":1,"base_instructions":"..."},
            {"slug":"gpt-hidden","display_name":"H","visibility":"hide"},
            {"slug":"--help","display_name":"not a name","visibility":"list"},
            {"slug":"gpt-a","visibility":"list"}]}"#;
        let model = |id: &str, name: &str| Model {
            id: id.into(),
            name: name.into(),
        };
        assert_eq!(
            listed(catalog),
            Ok(vec![model("gpt-b", "GPT B"), model("gpt-a", "gpt-a")])
        );
        assert!(listed(br#"{"models":[]}"#).unwrap_err().contains("비어"));
        assert!(listed(b"usage: codex")
            .unwrap_err()
            .contains("읽지 못했습니다"));
    }

    #[test]
    fn a_model_id_is_never_an_option_or_a_sentence() {
        for good in ["gpt-6.1-terra", "gpt-6-luna", "openai/gpt_6:free"] {
            assert!(is_model_id(good), "{good}");
        }
        let long = "a".repeat(101);
        for bad in ["", "-m", "--help", " gpt", "gpt 6", "모델", "a\nb", &long] {
            assert!(!is_model_id(bad), "{bad:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_output_of_a_program_is_bounded_in_size_and_time() {
        let echo = || {
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", "echo", "12345678"]);
            cmd
        };
        let soon = Duration::from_secs(30);
        assert_eq!(output_of(echo(), soon, 64).unwrap(), b"12345678\r\n");
        assert!(output_of(echo(), soon, 4).unwrap_err().contains("큽니다"));
        let mut fails = Command::new("cmd");
        fails.args(["/C", "exit", "3"]);
        assert!(output_of(fails, soon, 64).unwrap_err().contains("오류로"));
        let mut slow = Command::new("ping");
        slow.args(["-n", "30", "127.0.0.1"]);
        let started = Instant::now();
        let error = output_of(slow, Duration::from_millis(300), 64).unwrap_err();
        assert!(error.contains("답하지 않았습니다"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_counter_codex_did_not_report_is_not_zero() {
        let usage = fed(&[
            b"{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":0,\"output_tokens\":\"7\"}}\n",
        ])
        .seen
        .usage;
        assert_eq!(
            usage,
            Usage {
                input_tokens: Some(0),
                ..Usage::default()
            }
        );
        assert_eq!(
            serde_json::to_value(&usage).unwrap(),
            serde_json::json!({"inputTokens": 0, "cachedInputTokens": null,
                "outputTokens": null, "reasoningOutputTokens": null})
        );
    }

    #[test]
    fn a_long_event_is_skipped_without_being_kept() {
        let mut events = Events::default();
        events.feed(b"{\"type\":\"item.completed\",\"text\":\"");
        for _ in 0..1024 {
            events.feed(&[b'x'; 8192]);
            assert!(events.line.len() <= EVENT_LINE_LIMIT);
        }
        assert!(events.line.capacity() <= 2 * EVENT_LINE_LIMIT);
        events.feed(b"\"}\n{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":5}}\n");
        assert_eq!(events.seen.usage.input_tokens, Some(5));
    }

    /// `cmd` ends at once and leaves `ping` running with the pipes it inherited.
    #[cfg(windows)]
    fn leaving_a_process_behind() -> Command {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "/B", "ping", "-n", "20", "127.0.0.1"]);
        cmd
    }

    #[cfg(windows)]
    #[test]
    fn a_call_ends_though_a_process_it_started_keeps_the_pipe_open() {
        let started = Instant::now();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let cmd = leaving_a_process_behind();
        let result = drive(
            cmd,
            "prompt",
            "test",
            Duration::from_secs(60),
            &seen,
            &std::sync::atomic::AtomicBool::new(false),
        );
        assert_eq!(result, Ok(()));
        let took = started.elapsed();
        // `cmd` itself ends in a fraction of a second, and the output would end with
        // it if nothing else held the pipe. The call lasting the whole grace shows the
        // output had not ended: `ping` held the pipe when the call gave up waiting.
        assert!(took >= PIPE_GRACE, "nothing held the pipe: {took:?}");
        assert!(took < Duration::from_secs(10), "{took:?}");
    }

    #[test]
    fn an_answer_is_read_as_it_was_written() {
        let path = env::temp_dir().join(format!("timeschedule-answer-{}", uuid::Uuid::new_v4()));
        let fenced = " ```json\n{\"a\":1}\n```\n";
        fs::write(&path, fenced).unwrap();
        let read = read_answer(&path, 64);
        let over = read_answer(&path, 8);
        fs::remove_file(&path).unwrap();
        assert_eq!(read.as_deref(), Ok(fenced));
        assert!(over.unwrap_err().contains("크기"));
    }

    #[cfg(windows)]
    #[test]
    fn a_call_that_outlives_its_timeout_is_stopped() {
        let mut cmd = Command::new("ping");
        cmd.args(["-n", "30", "127.0.0.1"]);
        let started = Instant::now();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let result = drive(
            cmd,
            "prompt",
            "test",
            Duration::from_secs(1),
            &seen,
            &std::sync::atomic::AtomicBool::new(false),
        );
        assert!(result.unwrap_err().contains("초과"));
        let took = started.elapsed();
        assert!(took < Duration::from_secs(10), "{took:?}");
    }
}
