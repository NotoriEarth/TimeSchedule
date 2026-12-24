//! 프로젝트: the project cards, and one project with its info rows and tabs.
use super::parts::{control, paper, quiet, status};
use super::records::{date_groups, date_heading, date_total, entry_card, more};
use crate::app::{App, Message, Past, ProjectTab};
use crate::editor::{Form, Kind};
use crate::theme;
use crate::theme::size;
use chrono::{Datelike, Local, NaiveDate};
use iced::widget::{
    button, column, container, pick_list, row, scrollable, space, text, Column, Row,
};
use iced::{Alignment, Element, Length};

pub(crate) fn projects(app: &App) -> Element<'_, Message> {
    let mut c = column![].spacing(12);
    let Some(p) = app
        .snapshot
        .projects
        .iter()
        .find(|p| Some(&p.id) == app.project.as_ref())
    else {
        // 모든 프로젝트: a card per project; every record lives in 기록 보관함.
        return scrollable(project_cards(app))
            .id("projects-page")
            .spacing(crate::calendar_ui::SCROLL_GAP)
            .height(Length::Fill)
            .into();
    };
    // `shown`: the rows on screen are this project's. `fresh`: its latest read
    // succeeded, which alone may say that something is missing.
    let shown = app.rows_project == Some(Some(p.id.clone()));
    let fresh = app.entries_project.as_ref() == Some(&p.id);
    c = c
        .push(paper(project_info(app, p)))
        .push(project_tabs(app, shown));
    match app.project_tab {
        ProjectTab::Records => {
            // The capture state is the latest read's only, as on the info rows. While the
            // same project is read again the last one stands: the panel would go and come
            // back otherwise, and move the records under it.
            let reading_again = shown && app.loading;
            if (fresh || reading_again) && app.snapshot.chat_capture_project.as_ref() == Some(&p.id)
            {
                c = c.push(paper(past_days_panel(app, &p.id)));
            }
            c = record_list(app, c);
        }
        ProjectTab::Portfolio => c = c.push(paper(crate::project_record_ui::panel(app, p))),
    }
    scrollable(c)
        .id("projects-page")
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}

pub(crate) const NO_PROJECTS: &str = "프로젝트를 추가해 보세요.";

/// The width of a project card; as many as fit go on a line.
const PROJECT_CARD_WIDTH: f32 = 320.0;

/// 모든 프로젝트: one card per project, opening it when pressed. Its counts and states,
/// and the word that there are no projects, show only when this screen was read and
/// its latest read did not fail; while a read runs the last ones stay.
fn project_cards(app: &App) -> Element<'_, Message> {
    let read = app.rows_project == Some(None) && !app.last_read_failed;
    if app.snapshot.projects.is_empty() {
        if !read {
            return quiet("기록 확인 중");
        }
        return column![
            quiet(NO_PROJECTS),
            row![control("+ 프로젝트", Message::New(Kind::Project, None))]
        ]
        .spacing(10)
        .into();
    }
    let p = theme::palette(app.preferences.theme);
    let dot = |on: bool| {
        text("●")
            .size(size::CARD_DOT)
            .color(if on { p.green } else { p.muted })
    };
    let mut cards = Row::new().spacing(12);
    for project in &app.snapshot.projects {
        let mut heading = row![text(&project.title)
            .size(size::SUBTITLE)
            .width(Length::Fill)]
        .spacing(8)
        .align_y(Alignment::Center);
        if let Some(day) = app
            .snapshot
            .project_meta
            .get(&project.id)
            .and_then(|m| m.completed_on.as_deref())
        {
            heading = heading.push(
                row![dot(true), quiet(completed_label(day))]
                    .spacing(6)
                    .align_y(Alignment::Center),
            );
        }
        let mut body = column![heading].spacing(6);
        if !project.description.trim().is_empty() {
            body = body.push(
                text(project.description.trim())
                    .size(size::CONTROL)
                    .style(theme::muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
            );
        }
        match app.snapshot.project_cards.get(&project.id).filter(|_| read) {
            Some(card) => {
                body = body.push(quiet(match &card.last {
                    Some(last) => format!(
                        "기록 {}건 · 마지막 {}",
                        card.records,
                        date_heading(last, Local::now().year())
                    ),
                    None => "아직 기록이 없습니다".to_owned(),
                }));
                let linked = !project.repo_path.is_empty();
                let mut states = row![
                    dot(linked),
                    quiet(if linked {
                        "저장소 연결됨"
                    } else {
                        "저장소 미연결"
                    })
                ]
                .spacing(6)
                .align_y(Alignment::Center);
                if linked {
                    states = states
                        .push(quiet("·"))
                        .push(dot(card.capturing))
                        .push(quiet(if card.capturing {
                            "수집 켜짐"
                        } else {
                            "수집 꺼짐"
                        }));
                }
                body = body.push(states);
            }
            None => body = body.push(quiet("기록 확인 중")),
        }
        cards = cards.push(
            button(body)
                .padding(14)
                .width(PROJECT_CARD_WIDTH)
                .style(theme::secondary)
                .on_press(Message::Project(Some(project.id.clone()))),
        );
    }
    cards.wrap().vertical_spacing(12).into()
}

pub(crate) const NO_REPO_HINT: &str =
    "프로젝트 수정에서 로컬 Git 저장소 경로를 넣으면 채팅 자동 수집을 켤 수 있습니다";

/// The two lines on top of a project: what it is with its edit button, then its
/// repository and chat capture, each as a state in words and an action as a button.
fn project_info<'a>(
    app: &'a App,
    p: &'a timeschedule_core::diary::Project,
) -> Element<'a, Message> {
    // The description takes what the edit button leaves, so the button keeps its width.
    let description: Element<'_, Message> = if p.description.trim().is_empty() {
        space().width(Length::Fill).into()
    } else {
        text(p.description.trim())
            .size(size::BODY)
            .width(Length::Fill)
            .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
            .into()
    };
    let meta = app.snapshot.project_meta.get(&p.id);
    let completed = meta.and_then(|m| m.completed_on.as_deref());
    let state: Element<'_, Message> = match completed {
        Some(day) => status(app, "", true, completed_label(day)),
        None => status(app, "", false, "진행 중"),
    };
    // A long description wraps below; the edit button and the state stay on its
    // first line.
    let about = row![
        description,
        control("프로젝트 수정", Message::EditForm(Form::project(p.clone()))),
        state,
        control(
            if completed.is_some() {
                "진행 중으로"
            } else {
                "완료로 표시"
            },
            Message::SetProjectCompleted(p.id.clone(), completed.is_none()),
        )
        .on_press_maybe(
            (!app.busy).then(|| Message::SetProjectCompleted(p.id.clone(), completed.is_none())),
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Start);
    let mut info = column![about].spacing(8);
    // A completed project without a record made since its completion asks for one.
    if crate::project_record_ui::wants_final(app, p) {
        let open = app
            .project_record
            .as_ref()
            .is_some_and(crate::project_record_ui::Panel::running);
        let make = Message::ProjectRecord(crate::project_record_ui::Action::Final(p.id.clone()));
        info = info.push(
            container(
                row![
                    text(crate::project_record_ui::FINAL_ASK)
                        .size(size::CONTROL)
                        .width(Length::Fill)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
                    control(crate::project_record_ui::FINAL_BUTTON, make.clone())
                        .on_press_maybe((!open && app.store.is_some()).then_some(make)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(theme::surface),
        );
    }
    let linked = !p.repo_path.is_empty();
    // The capture state comes with this project's latest read; while a read runs, or
    // when it failed, the state is unknown and the button waits. (A toggle reads again,
    // so a kept older state could say the opposite of what was just saved.)
    let known = app.entries_project.as_ref() == Some(&p.id);
    let watching = known && app.snapshot.chat_capture_project.as_ref() == Some(&p.id);
    let mut sources = Row::new().spacing(10).align_y(Alignment::Center);
    if meta.is_some_and(|m| !m.github_url.is_empty()) {
        sources = sources.push(control("GitHub", Message::OpenGithub(p.id.clone())));
    }
    sources = sources.push(status(
        app,
        "Git 저장소",
        linked,
        if linked { "연결됨" } else { "미연결" },
    ));
    if linked {
        sources = sources.push(
            text(&p.repo_path)
                .size(size::NOTE)
                .style(theme::muted)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph),
        );
    }
    if linked || watching {
        sources = sources
            .push(quiet("·"))
            .push(status(
                app,
                "채팅 자동 수집",
                watching,
                match (known, watching) {
                    (false, _) => "확인 중",
                    (true, true) => "켜짐",
                    (true, false) => "꺼짐",
                },
            ))
            .push(
                control(
                    if watching { "끄기" } else { "켜기" },
                    Message::SetChatCapture(p.id.clone(), !watching),
                )
                .on_press_maybe(known.then(|| Message::SetChatCapture(p.id.clone(), !watching))),
            );
        info = info.push(sources.wrap());
    } else {
        info = info.push(sources.wrap()).push(quiet(NO_REPO_HINT));
    }
    info.into()
}

/// "완료 · 12월 1일" for a completion date; the year shows only when it is not this one.
pub(crate) fn completed_label(day: &str) -> String {
    match NaiveDate::parse_from_str(day, "%Y-%m-%d") {
        Ok(d) if d.year() == Local::now().year() => format!("완료 · {}월 {}일", d.month(), d.day()),
        Ok(d) => format!("완료 · {}년 {}월 {}일", d.year(), d.month(), d.day()),
        Err(_) => "완료".into(),
    }
}

/// The tabs under a project's info rows, the open one highlighted. The count comes
/// only from rows read for this project. ‘작업 중…’ shows here while the app is busy,
/// not while a project record or daily records are made.
fn project_tabs<'a>(app: &'a App, known: bool) -> Element<'a, Message> {
    let records = if !known {
        "기록".to_owned()
    } else if app.rows_more {
        format!("기록 · {}+", app.snapshot.entries.len())
    } else {
        format!("기록 · {}", app.snapshot.entries.len())
    };
    let mut tabs = Row::new().spacing(6);
    for (label, tab) in [
        (records, ProjectTab::Records),
        ("포트폴리오".to_owned(), ProjectTab::Portfolio),
    ] {
        tabs = tabs.push(control(label, Message::ProjectTab(tab)).style(
            if app.project_tab == tab {
                theme::primary
            } else {
                theme::secondary
            },
        ));
    }
    if app.busy {
        tabs = tabs.push(quiet("작업 중…"));
    }
    tabs.align_y(Alignment::Center).wrap().into()
}

pub(crate) const NO_PROJECT_RECORDS: &str =
    "이 프로젝트에 남긴 기록이 없습니다. ‘+ 기록’으로 시작하세요.";

/// The diary records, newest date first, one heading per date. The count is every
/// record of that date; a date the loaded rows only begin says how many are shown
/// and that more follow.
fn record_list<'a>(app: &'a App, mut c: Column<'a, Message>) -> Column<'a, Message> {
    // Rows read for another choice stay off screen until this one's rows arrive.
    if app.rows_project.as_ref() != Some(&app.project) {
        return c;
    }
    for (date, entries) in date_groups(&app.snapshot.entries) {
        let shown = entries.len() as u32;
        let total = date_total(app, date, shown);
        let mut heading = format!("{} · {total}건", date_heading(date, Local::now().year()));
        if shown < total {
            heading.push_str(&format!(" · {shown}건 표시 · 더 불러오면 이어집니다"));
        }
        let mut day = column![text(heading).size(size::BODY).style(theme::muted)].spacing(4);
        for e in entries {
            day = day.push(entry_card(app, e));
        }
        c = c.push(day);
    }
    // Only rows loaded for this very project can show it has none.
    if app.project.is_some()
        && app.entries_project == app.project
        && app.snapshot.entries.is_empty()
        && !app.loading
    {
        c = c.push(quiet(NO_PROJECT_RECORDS));
    }
    if app.more {
        c = c.push(more(app));
    }
    c
}

/// What the project screen says about making the daily records of the days before the
/// capture was turned on: the button, the question with its count, or the progress.
fn past_days_panel<'a>(app: &'a App, project: &str) -> Element<'a, Message> {
    match app.past_days.get(project) {
        Some(Past::Due | Past::Checking) => quiet("지난 대화 확인 중…"),
        Some(Past::Ask(days, _)) => column![
            text(past_days_question(days)).size(size::CONTROL),
            row![
                button(text("지금 모두 정리").size(size::CONTROL))
                    .padding([7, 10])
                    .style(theme::secondary)
                    .on_press_maybe(
                        app.past_days_can_start()
                            .then(|| Message::MakePastDays(project.to_owned()))
                    ),
                control("나중에", Message::DismissPastDays(project.to_owned()))
            ]
            .spacing(6)
        ]
        .spacing(6)
        .into(),
        Some(Past::Making) => row![
            quiet("지난 대화 정리 중…"),
            control("정리 멈추기", Message::StopPastDays(project.to_owned()))
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
        _ if app.daily_making => quiet("하루 정리 만드는 중…"),
        _ => control("지난 대화 정리", Message::CheckPastDays(project.to_owned())).into(),
    }
}

/// The question the owner is asked before the past days are made. Each day asks the model once.
pub(crate) fn past_days_question(days: &[NaiveDate]) -> String {
    let count = days.len();
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return String::new();
    };
    format!(
        "지난 대화가 {count}일 있습니다 ({first} ~ {last}). 모두 정리하면 모델을 {count}번 부릅니다."
    )
}

/// The label of the picker entry that shows a card for every project.
pub(crate) const ALL_PROJECTS: &str = "모든 프로젝트";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectChoice {
    pub(crate) id: Option<String>,
    pub(crate) title: String,
}

impl std::fmt::Display for ProjectChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.title)
    }
}

/// What the project picker offers, all projects first, and the entry on show.
pub(crate) fn project_choices(app: &App) -> (Vec<ProjectChoice>, Option<ProjectChoice>) {
    let choices: Vec<_> = std::iter::once(ProjectChoice {
        id: None,
        title: ALL_PROJECTS.into(),
    })
    .chain(app.snapshot.projects.iter().map(|p| ProjectChoice {
        id: Some(p.id.clone()),
        title: p.title.clone(),
    }))
    .collect();
    let selected = choices.iter().find(|c| c.id == app.project).cloned();
    (choices, selected)
}

/// The project screen's picker at the front of its toolbar: every project, and all.
pub(super) fn project_picker(app: &App) -> Element<'_, Message> {
    let (choices, selected) = project_choices(app);
    pick_list(choices, selected, |choice| Message::Project(choice.id))
        .text_size(size::CONTROL)
        .padding([6, 10])
        .width(220)
        .into()
}
