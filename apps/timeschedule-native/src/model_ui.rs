//! 설정 › 기록과 하루 정리 › ‘사용할 모델’ and ‘모델 사용량’: which model the app makes
//! each kind of record with, and what the calls used so far. Showing them calls no model.
use crate::theme::size;
use crate::{
    app::{kst_today, App, Message, Page, SettingsSection},
    views::{quiet, subtitle},
};
use chrono::NaiveDate;
use iced::{
    widget::{container, pick_list, row, text, Column},
    Alignment, Element, Length, Task,
};
use timeschedule_core::{
    model_usage::{self, Purpose, Report, Used},
    project_record,
    terra::{self, Model},
};
use timeschedule_desktop::preferences::Preferences;

/// What the two parts show, as last read.
#[derive(Default)]
pub struct Panel {
    /// The models Codex offers, asked for each time the section opens: the app stays open
    /// for days, while Codex is updated or logged in as someone else.
    pub(crate) models: Option<Result<Vec<Model>, String>>,
    pub(crate) reading_models: bool,
    pub(crate) usage: Option<Result<Report, String>>,
    /// The latest reading of the usage: an earlier one that ends after it is dropped.
    usage_generation: u64,
    /// The Korean day the usage was last read for: ‘이번 달’ is the month it is in.
    pub(crate) usage_day: Option<NaiveDate>,
}

#[derive(Clone, Debug)]
pub enum Action {
    Choose(Purpose, String),
    ModelsRead(Result<Vec<Model>, String>),
    UsageRead(u64, Result<Report, String>),
}

fn label(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Daily => "하루 정리",
        Purpose::Project => "프로젝트 기록",
    }
}

/// The model used while none is chosen.
fn default_model(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Daily => terra::MODEL,
        Purpose::Project => project_record::MODEL,
    }
}

/// The model the app makes the records of `purpose` with.
pub(crate) fn chosen(preferences: &Preferences, purpose: Purpose) -> &str {
    match purpose {
        Purpose::Daily => &preferences.daily_model,
        Purpose::Project => &preferences.project_model,
    }
    .as_deref()
    .unwrap_or(default_model(purpose))
}

/// Whether the section is on screen in an app that holds the data folder. Another app
/// reads nothing.
fn shown(app: &App) -> bool {
    app.page == Page::Settings
        && app.settings_section == SettingsSection::Records
        && app._instance.is_some()
}

/// Reads all the section shows, if it is on screen: when it opens, and by ↻.
pub(crate) fn open(app: &mut App) -> Task<Message> {
    if !shown(app) {
        return Task::none();
    }
    let usage = read_usage(app);
    if app.model_ui.reading_models {
        return usage;
    }
    app.model_ui.reading_models = true;
    Task::batch([usage, read(terra::models, Action::ModelsRead)])
}

/// Reads the usage again, if the section is on screen: also when a job that may have
/// called a model ends.
pub(crate) fn read_usage(app: &mut App) -> Task<Message> {
    if !shown(app) {
        return Task::none();
    }
    let today = kst_today();
    let panel = &mut app.model_ui;
    panel.usage_generation += 1;
    panel.usage_day = Some(today);
    let generation = panel.usage_generation;
    let data_dir = app.data_dir.clone();
    read(
        move || {
            let vault = crate::record_original::originals_vault(&data_dir)
                .map_err(|_| "문서 저장소를 열지 못해 사용량을 읽지 못했습니다.")?;
            model_usage::read(&vault, today)
        },
        move |result| Action::UsageRead(generation, result),
    )
}

/// Reads the usage again on a new day, so ‘이번 달’ stays this month.
pub(crate) fn day_changed(app: &mut App) -> Task<Message> {
    if app.model_ui.usage_day.is_none_or(|day| day == kst_today()) {
        return Task::none();
    }
    read_usage(app)
}

fn read<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
    action: impl Fn(Result<T, String>) -> Action + Send + 'static,
) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(work)
                .await
                .map_err(|e| format!("작업 실행 실패: {e}"))?
        },
        move |result| Message::Model(action(result)),
    )
}

pub(crate) fn update(app: &mut App, action: Action) -> Task<Message> {
    match action {
        Action::Choose(purpose, id) => {
            if chosen(&app.preferences, purpose) == id {
                return Task::none();
            }
            // The default is kept as no choice, so it follows the app when that changes.
            let choice = (id != default_model(purpose)).then_some(id);
            match purpose {
                Purpose::Daily => app.preferences.daily_model = choice,
                Purpose::Project => app.preferences.project_model = choice,
            }
            return app.save_preferences();
        }
        Action::ModelsRead(result) => {
            app.model_ui.reading_models = false;
            app.model_ui.models = Some(result);
        }
        Action::UsageRead(generation, result) => {
            if generation == app.model_ui.usage_generation {
                app.model_ui.usage = Some(result);
            }
        }
    }
    Task::none()
}

/// A model in a pick list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// What the pick list of `purpose` offers, and the one in use. Without Codex's list
/// these are the app's own models; the model in use is always among them.
pub(crate) fn choices(
    offered: Option<&[Model]>,
    purpose: Purpose,
    in_use: &str,
) -> (Vec<Choice>, Choice) {
    let own = [Purpose::Daily, Purpose::Project].map(default_model);
    let mut ids: Vec<&str> = match offered {
        Some(models) => models.iter().map(|m| m.id.as_str()).collect(),
        None => own.to_vec(),
    };
    for id in [default_model(purpose), in_use] {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let choice = |id: &str| {
        let known = offered.and_then(|models| models.iter().find(|m| m.id == id));
        let mut label = known.map_or(id, |m| m.name.as_str()).to_owned();
        if id == default_model(purpose) {
            label.push_str(" · 기본");
        }
        if offered.is_some() && known.is_none() {
            label.push_str(" · 목록에 없음");
        }
        Choice {
            id: id.to_owned(),
            label,
        }
    };
    (ids.into_iter().map(choice).collect(), choice(in_use))
}

/// `6052` as it is, `605305` as "60.5만".
pub(crate) fn tokens(n: u64) -> String {
    if n < 10_000 {
        format!("{n}")
    } else {
        format!("{:.1}만", n as f64 / 10_000.0)
    }
}

/// The three cells of a usage row: what for and which model, how often, what it used.
pub(crate) fn usage_row(used: &Used) -> [String; 3] {
    let mut spent = format!(
        "입력 {}(캐시 {}) · 출력 {}",
        tokens(used.input),
        tokens(used.cached),
        tokens(used.output)
    );
    if used.failed > 0 {
        spent.push_str(&format!(" · 실패 {}번", used.failed));
    }
    if used.uncounted > 0 {
        spent.push_str(&format!(" · 토큰을 모르는 호출 {}번", used.uncounted));
    }
    [
        format!("{} · {}", label(used.purpose), used.model),
        format!("{}번", used.calls),
        spent,
    ]
}

/// ‘사용할 모델’: a pick list for each kind of record.
pub(crate) fn model_choice(app: &App) -> Element<'_, Message> {
    let read = app.model_ui.models.as_ref();
    let offered = read.and_then(|r| r.as_deref().ok());
    // Not the short list that Codex's is about to replace: an open one would keep the
    // place under the pointer, where another model would be then.
    let settled = offered.is_some() || (read.is_some() && !app.model_ui.reading_models);
    let mut c = Column::new().spacing(10).push(subtitle("사용할 모델"));
    for purpose in [Purpose::Daily, Purpose::Project] {
        let (models, in_use) = choices(offered, purpose, chosen(&app.preferences, purpose));
        let model: Element<'_, Message> = if settled {
            pick_list(models, Some(in_use), move |choice| {
                Message::Model(Action::Choose(purpose, choice.id))
            })
            .text_size(size::CONTROL)
            .padding([6, 10])
            .width(320)
            .into()
        } else {
            container(text(in_use.label).size(size::CONTROL))
                .padding([6, 10])
                .into()
        };
        c = c.push(
            row![text(label(purpose)).size(size::CONTROL).width(110), model]
                .spacing(10)
                .align_y(Alignment::Center),
        );
    }
    c = c.push(quiet(
        "다음에 만들 때부터 씁니다. 이미 만든 기록은 그대로입니다.",
    ));
    if app.model_ui.reading_models && !settled {
        c = c.push(quiet("Codex의 모델 목록을 읽는 중…"));
    } else if let Some(Err(e)) = read {
        c = c.push(quiet(format!(
            "Codex의 모델 목록을 가져오지 못해 기본 모델과 고른 모델만 보입니다. {e}"
        )));
    }
    c.into()
}

/// ‘모델 사용량’: what the calls of this month and all of them used.
pub(crate) fn usage(app: &App) -> Element<'_, Message> {
    let mut c = Column::new().spacing(8).push(subtitle("모델 사용량"));
    let report = match &app.model_ui.usage {
        None if app._instance.is_none() => {
            return c
                .push(quiet("데이터 폴더를 열지 못해 사용량을 읽지 않았습니다."))
                .into()
        }
        None => return c.push(quiet("사용량을 읽는 중…")).into(),
        Some(Err(e)) => return c.push(quiet(e.as_str())).into(),
        Some(Ok(report)) => report,
    };
    if let Some(since) = report.since {
        c = c.push(quiet("이번 달"));
        if report.month.is_empty() {
            c = c.push(text("모델을 부른 기록이 없습니다.").size(size::CONTROL));
        }
        c = usage_rows(c, &report.month).push(quiet(format!("전체 ({since}부터)")));
        c = usage_rows(c, &report.all);
    } else {
        c = c.push(quiet("아직 모델을 부른 기록이 없습니다."));
    }
    if report.unread > 0 {
        c = c.push(quiet(format!(
            "읽지 못한 사용량 줄·파일·폴더 {}개는 합계에 없습니다.",
            report.unread
        )));
    }
    c.into()
}

fn usage_rows<'a>(mut c: Column<'a, Message>, rows: &[Used]) -> Column<'a, Message> {
    for used in rows {
        let [what, calls, spent] = usage_row(used);
        c = c.push(
            row![
                text(what).size(size::CONTROL).width(230),
                text(calls).size(size::CONTROL).width(45),
                text(spent).size(size::CONTROL).width(Length::Fill),
            ]
            .spacing(10),
        );
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, name: &str) -> Model {
        Model {
            id: id.into(),
            name: name.into(),
        }
    }
    fn labels(choices: &[Choice]) -> Vec<&str> {
        choices.iter().map(|c| c.label.as_str()).collect()
    }

    #[test]
    fn without_a_list_the_apps_own_models_and_the_one_in_use_are_offered() {
        let (all, in_use) = choices(None, Purpose::Daily, terra::MODEL);
        assert_eq!(labels(&all), ["gpt-6.1-terra · 기본", "gpt-6.2-astra"]);
        assert_eq!(in_use, all[0]);
        // The default is each purpose's own.
        let (all, in_use) = choices(None, Purpose::Project, "gpt-6-luna");
        assert_eq!(
            labels(&all),
            ["gpt-6.1-terra", "gpt-6.2-astra · 기본", "gpt-6-luna"]
        );
        // Not known to be missing: there is no list to look in.
        assert_eq!(in_use.label, "gpt-6-luna");
    }

    #[test]
    fn a_model_that_left_the_list_stays_in_use_and_says_so() {
        let offered = [
            model("gpt-7-astra", "GPT-7 Astra"),
            model("gpt-6.1-terra", "GPT-6.1 Terra"),
        ];
        let (all, in_use) = choices(Some(&offered), Purpose::Daily, "gpt-6-luna");
        assert_eq!(
            labels(&all),
            [
                "GPT-7 Astra",
                "GPT-6.1 Terra · 기본",
                "gpt-6-luna · 목록에 없음"
            ]
        );
        assert_eq!(in_use.id, "gpt-6-luna");
        let (all, _) = choices(Some(&offered), Purpose::Project, "gpt-7-astra");
        assert_eq!(
            labels(&all)[2],
            "gpt-6.2-astra · 기본 · 목록에 없음",
            "the way back to the default stays"
        );
    }

    #[test]
    fn a_usage_row_says_failures_and_unknown_tokens_only_when_there_are_any() {
        let mut used = Used {
            purpose: Purpose::Daily,
            model: "gpt-6.1-terra".into(),
            calls: 11,
            failed: 0,
            uncounted: 0,
            input: 605_305,
            cached: 34_176,
            output: 9_999,
        };
        assert_eq!(
            usage_row(&used),
            [
                "하루 정리 · gpt-6.1-terra",
                "11번",
                "입력 60.5만(캐시 3.4만) · 출력 9999"
            ]
        );
        used.failed = 2;
        used.uncounted = 1;
        assert_eq!(
            usage_row(&used)[2],
            "입력 60.5만(캐시 3.4만) · 출력 9999 · 실패 2번 · 토큰을 모르는 호출 1번"
        );
    }
}
