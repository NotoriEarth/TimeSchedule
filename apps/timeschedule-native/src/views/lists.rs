//! The plain lists: 날짜 미정, 노트 and the search results.
use super::parts::{control, paper, quiet, title};
use crate::app::{App, Message};
use crate::editor::Form;
use crate::theme;
use crate::theme::size;
use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Length};
use timeschedule_core::diary::SearchHit;
use timeschedule_core::storage::Task;

pub(crate) fn tasks(app: &App) -> Element<'_, Message> {
    let mut c = column![quiet(
        "날짜를 정하면 다이어리와 위젯의 해당 날짜에 함께 표시됩니다."
    )]
    .spacing(10);
    for task in app.snapshot.tasks.iter().filter(|t| t.date.is_none()) {
        c = c.push(paper(task_card(app, task)));
    }
    scrollable(c)
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}

pub(crate) fn task_card<'a>(app: &'a App, task: &'a Task) -> Element<'a, Message> {
    let tick = button(text(if task.completed { "✓" } else { "□" }).size(size::GLYPH))
        .style(theme::text_button);
    let tick = if app.busy {
        tick
    } else {
        tick.on_press(Message::ToggleTask(task.id.clone()))
    };
    row![
        tick,
        button(
            column![
                text(&task.title).size(size::CONTROL),
                quiet(task.date.as_deref().unwrap_or("날짜 없음"))
            ]
            .spacing(3)
        )
        .style(theme::text_button)
        .width(Length::Fill)
        .on_press(Message::EditForm(Form::task(task.clone())))
    ]
    .spacing(5)
    .into()
}

pub(crate) fn notes(app: &App) -> Element<'_, Message> {
    let mut c = column![quiet("제목을 선택하면 본문을 불러옵니다.")].spacing(10);
    for n in &app.snapshot.notes {
        c = c.push(control(
            format!(
                "{}  ·  {}",
                n.title,
                &n.updated_at[..10.min(n.updated_at.len())]
            ),
            Message::FetchForm(SearchHit {
                id: n.id.clone(),
                kind: "note".into(),
                title: n.title.clone(),
                excerpt: String::new(),
                date: None,
                project_id: None,
            }),
        ));
    }
    scrollable(c)
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}

pub(crate) fn search_results(app: &App) -> Element<'_, Message> {
    let mut c = column![title("검색 결과"), quiet("최대 50개 · 제목 또는 본문 검색")].spacing(10);
    if app.searching {
        c = c.push(quiet("검색 중…"));
    }
    for hit in &app.search_results {
        c = c.push(
            button(
                column![
                    text(&hit.title).size(size::SUBTITLE),
                    quiet(&hit.excerpt),
                    quiet(hit.date.as_deref().unwrap_or(""))
                ]
                .spacing(6),
            )
            .padding(12)
            .width(Length::Fill)
            .style(theme::secondary)
            .on_press(if hit.kind == "project" {
                Message::Project(Some(hit.id.clone()))
            } else {
                Message::FetchForm(hit.clone())
            }),
        );
    }
    if !app.searching && app.search_results.is_empty() {
        c = c.push(quiet("일치하는 기록이 없습니다."));
    }
    scrollable(c)
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}
