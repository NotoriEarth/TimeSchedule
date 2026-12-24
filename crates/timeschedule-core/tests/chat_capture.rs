//! The switch that says whose chats are captured, and which folder each project owns.
use std::{fs, path::PathBuf};
use timeschedule_core::{diary::ProjectInput, storage::Storage};
use uuid::Uuid;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("ts-capture-{}", Uuid::new_v4()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn folder(&self, name: &str) -> String {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path.to_string_lossy().into()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn project(store: &Storage, id: Option<&str>, repo_path: &str) -> String {
    store
        .save_project(ProjectInput {
            id: id.map(str::to_owned),
            title: "작업".into(),
            description: String::new(),
            repo_path: repo_path.into(),
        })
        .unwrap()
        .id
}

/// Whether each listed folder is captured, and with Claude Code.
fn captured(store: &Storage) -> Vec<(bool, bool)> {
    store
        .originals_projects()
        .unwrap()
        .iter()
        .map(|p| (p.capture, p.claude))
        .collect()
}

#[test]
fn capture_is_switched_on_for_a_folder_that_is_there_and_ends_when_the_project_moves() {
    let dir = Temp::new();
    let store = Storage::open(":memory:").unwrap();
    let id = project(&store, None, "");
    let refused = "먼저 프로젝트에 로컬 저장소 폴더를 연결하세요.";
    assert_eq!(store.set_chat_capture(&id, true).unwrap_err(), refused);
    let gone = dir.0.join("gone").to_string_lossy().into_owned();
    project(&store, Some(&id), &gone);
    assert_eq!(store.set_chat_capture(&id, true).unwrap_err(), refused);
    assert!(!store.chat_capture_enabled(&id).unwrap());

    project(&store, Some(&id), &dir.folder("repo"));
    assert_eq!(captured(&store), [(false, false)]);
    store.set_chat_capture(&id, true).unwrap();
    assert!(store.chat_capture_enabled(&id).unwrap());
    assert_eq!(captured(&store), [(true, true)]);
    store.set_capture_sources(&id, true, false).unwrap();
    assert_eq!(captured(&store), [(true, false)]);

    project(&store, Some(&id), &dir.folder("moved"));
    assert!(!store.chat_capture_enabled(&id).unwrap());
    assert_eq!(captured(&store), [(false, false)]);
    project(&store, Some(&id), &dir.folder("repo"));
    assert!(store.chat_capture_enabled(&id).unwrap());

    store.set_chat_capture(&id, false).unwrap();
    assert!(!store.chat_capture_enabled(&id).unwrap());
    assert_eq!(captured(&store), [(false, false)]);
}

#[test]
fn of_two_projects_on_one_folder_the_captured_one_owns_it_and_two_captured_are_refused() {
    let dir = Temp::new();
    let store = Storage::open(":memory:").unwrap();
    let repo = dir.folder("repo");
    let first = project(&store, None, &repo);
    let second = project(&store, None, &repo);
    store.set_chat_capture(&second, true).unwrap();
    let owners = store.originals_projects().unwrap();
    assert_eq!(owners.len(), 1);
    assert_eq!((owners[0].id.as_str(), owners[0].capture), (&*second, true));
    store.set_chat_capture(&first, true).unwrap();
    assert_eq!(
        store.originals_projects().err().unwrap(),
        "같은 저장소에 채팅 수집 프로젝트가 두 개 연결되어 있습니다."
    );
}

/// Version 12 is the last one before the upgrade steps that touch the chat tables.
#[test]
fn a_version_12_diary_keeps_its_chat_excerpts_their_links_and_its_switch() {
    let dir = Temp::new();
    let db = dir.0.join("schedule.db");
    let store = Storage::open(&db).unwrap();
    let id = project(&store, None, &dir.folder("repo"));
    store.set_chat_capture(&id, true).unwrap();
    drop(store);
    let chat = Uuid::new_v4().to_string();
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute(
            "INSERT INTO diary_entries(id,project_id,date,kind,title,body,source_ref,source_body,updated_at)
             VALUES(?2,?1,'2026-11-19','note','Codex 채팅 · 파란 우산','고친 글','codex-chat:p:s','원래 글','2026-11-19')",
            [&id, &chat],
        )
        .unwrap();
        c.execute(
            "INSERT INTO codex_chat_sessions(project_id,session_id,entry_id,file_size,modified,index_title,generated_title)
             VALUES(?1,'s',?2,10,20,'','Codex 채팅 · 파란 우산')",
            [&id, &chat],
        )
        .unwrap();
        c.execute_batch(
            "ALTER TABLE codex_chat_projects DROP COLUMN include_claude;
             DROP TABLE chat_experience_evidence;
             ALTER TABLE portfolio_editions DROP COLUMN carried_edit;
             PRAGMA user_version=12",
        )
        .unwrap();
    }
    let store = Storage::open(&db).unwrap();
    let entry = store.get_entry(&chat).unwrap();
    assert_eq!(
        (
            entry.title.as_str(),
            entry.body.as_str(),
            entry.source_body.as_str(),
            entry.source_ref.as_deref()
        ),
        (
            "Codex 채팅 · 파란 우산",
            "고친 글",
            "원래 글",
            Some("codex-chat:p:s")
        )
    );
    // 0.45.0 makes an excerpt again when its session has no row here.
    let link = rusqlite::Connection::open(&db)
        .unwrap()
        .query_row(
            "SELECT session_id,entry_id,file_size FROM codex_chat_sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(link, ("s".to_owned(), chat, -1));
    assert!(store.chat_capture_enabled(&id).unwrap());
    // Claude Code became a source later: a switch from before it is on for Codex alone.
    assert_eq!(captured(&store), [(true, false)]);
}
