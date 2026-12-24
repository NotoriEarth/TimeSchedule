//! Which projects' AI chats are captured. The owner turns a project on. Its session
//! files are then kept (`chat_originals`) and its daily records made and shown
//! (`daily_record`).
use crate::{
    chat_originals::OriginalsProject,
    project_records::repo_key,
    storage::{database_error, Storage},
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub(crate) mod command;
pub(crate) mod transcript;

/// `codex_chat_projects` is the switch. `codex_chat_sessions` said which diary entry
/// held the excerpt of a session. Nothing has read or written it since 0.46.0, and it
/// stays because existing databases have it.
pub(crate) fn migrate(c: &Connection) -> Result<(), String> {
    c.execute_batch("CREATE TABLE codex_chat_projects(
        project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE, repo_key TEXT NOT NULL);
        CREATE TABLE codex_chat_sessions(
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, session_id TEXT NOT NULL,
        entry_id TEXT NOT NULL, file_size INTEGER NOT NULL, modified INTEGER NOT NULL,
        index_title TEXT NOT NULL, generated_title TEXT NOT NULL,
        PRIMARY KEY(project_id,session_id));
        PRAGMA user_version=9;").map_err(database_error)
}

impl Storage {
    pub fn chat_capture_enabled(&self, project: &str) -> Result<bool, String> {
        let c = self.connection()?;
        let item = c.query_row(
            "SELECT p.repo_path,w.repo_key FROM projects p JOIN codex_chat_projects w ON w.project_id=p.id WHERE p.id=?1",
            [project],
            |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)),
        ).optional().map_err(database_error)?;
        Ok(item.is_some_and(|(path, key)| repo_key(&path) == key))
    }

    pub fn set_chat_capture(&self, project: &str, enabled: bool) -> Result<(), String> {
        self.set_capture_sources(project, enabled, true)
    }

    pub fn set_capture_sources(
        &self,
        project: &str,
        enabled: bool,
        include_claude: bool,
    ) -> Result<(), String> {
        let c = self.connection()?;
        if enabled {
            let path: String = c
                .query_row(
                    "SELECT repo_path FROM projects WHERE id=?1",
                    [project],
                    |r| r.get(0),
                )
                .map_err(database_error)?;
            if !Path::new(&path).is_absolute() || !Path::new(&path).is_dir() {
                return Err("먼저 프로젝트에 로컬 저장소 폴더를 연결하세요.".into());
            }
            c.execute(
                "INSERT INTO codex_chat_projects(project_id,repo_key,include_claude) VALUES(?1,?2,?3)
                 ON CONFLICT(project_id) DO UPDATE SET repo_key=excluded.repo_key,include_claude=excluded.include_claude",
                params![project, repo_key(&path),include_claude],
            )
            .map_err(database_error)?;
        } else {
            c.execute(
                "DELETE FROM codex_chat_projects WHERE project_id=?1",
                [project],
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    /// Every project with a repository folder, one per folder, and whether its chats
    /// are captured. A project that is not captured still owns the sessions in its
    /// folder, so a project above it does not keep them.
    pub fn originals_projects(&self) -> Result<Vec<OriginalsProject>, String> {
        let c = self.connection()?;
        let mut q = c.prepare(
            "SELECT p.id,p.title,p.repo_path,w.repo_key,COALESCE(w.include_claude,0) FROM projects p LEFT JOIN codex_chat_projects w ON w.project_id=p.id ORDER BY w.project_id IS NULL"
        ).map_err(database_error)?;
        let rows = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, bool>(4)?,
                ))
            })
            .map_err(database_error)?;
        let mut projects: Vec<OriginalsProject> = Vec::new();
        for row in rows {
            let (id, title, path, enabled_key, claude) = row.map_err(database_error)?;
            if !Path::new(&path).is_absolute() {
                continue;
            }
            let root = repo_key(&path);
            // Capture was switched on for the folder the project had then.
            let capture = enabled_key.as_deref() == Some(root.as_str());
            let project = OriginalsProject {
                id,
                title,
                root,
                capture,
                claude: capture && claude,
            };
            match projects.iter_mut().find(|p| p.root == project.root) {
                Some(same) if capture && same.capture => {
                    return Err(
                        "같은 저장소에 채팅 수집 프로젝트가 두 개 연결되어 있습니다.".into(),
                    );
                }
                // Of two projects on one folder, the captured one stands for it.
                Some(same) if capture => *same = project,
                Some(_) => {}
                None => projects.push(project),
            }
        }
        Ok(projects)
    }
}
