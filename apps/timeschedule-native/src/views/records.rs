//! 기록 보관함, and the record card and date headings the project screen shares.
use super::parts::{control, kind_label, quiet, WEEKDAYS};
use crate::app::{App, Message};
use crate::editor::Form;
use crate::theme;
use crate::theme::size;
use chrono::{Datelike, NaiveDate};
use iced::widget::{button, column, container, scrollable, text};
use iced::{Element, Length};
use timeschedule_core::diary::EntrySummary;

pub(crate) fn records(app: &App) -> Element<'_, Message> {
    let mut c = column![quiet(
        "모든 날짜의 노트, 개발 기록, 트러블슈팅과 저장한 초안"
    )]
    .spacing(12);
    for entry in &app.snapshot.entries {
        c = c.push(column![quiet(&entry.date), entry_card(app, entry)].spacing(4));
    }
    if app.snapshot.entries.is_empty() {
        c = c.push(quiet("아직 기록이 없습니다. 첫 기록을 남겨 보세요."));
    }
    if app.more {
        c = c.push(more(app));
    }
    scrollable(c)
        .id("records-page")
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}

pub(crate) fn entry_card<'a>(app: &'a App, entry: &'a EntrySummary) -> Element<'a, Message> {
    use timeschedule_core::timeline::reference_line;
    let expanded = app.expanded.contains(&entry.id);
    // A timeline read when the card was opened (which may have completed a
    // past record's start or commits) outlives folding it again; the list's
    // own copy is only the fallback before the first opening.
    let loaded = app.timelines.get(&entry.id);
    let current = loaded.unwrap_or(&entry.timeline);
    let mut head = column![
        quiet(kind_label(&entry.kind)),
        text(format!(
            "{} {}",
            if expanded { "−" } else { "+" },
            entry.title
        ))
        .size(size::CONTROL)
    ]
    .spacing(3);
    // Folded: the start (or source/typed time) and the summary chosen from the
    // original. Unfolded, the full text replaces the summary: never both.
    if !expanded {
        head = head.push(quiet(reference_line(&entry.date, current)));
        if !entry.summary.is_empty() {
            head = head.push(text(&entry.summary).size(size::NOTE));
        }
    }
    let mut c = column![button(head)
        .width(Length::Fill)
        .style(theme::text_button)
        .on_press(Message::ToggleEntry(entry.id.clone()))]
    .spacing(8);
    if expanded {
        if let Some(full) = app.bodies.get(&entry.id) {
            let timeline_ref = current;
            // Reading order: start, the record, completion or status, then
            // commits and the original.
            c = c
                .push(crate::calendar_ui::reference_view(&full.date, timeline_ref))
                .push(text(&full.body).size(size::RECORD_BODY));
            if let Some(tail) = loaded.and_then(crate::calendar_ui::timeline_tail) {
                c = c.push(tail);
            }
            if !full.source_url.is_empty() {
                c = c.push(control(
                    "출처 링크 열기 ↗",
                    Message::Source(full.source_url.clone()),
                ));
            }
            // A collected record's unchangeable source. An automatic record's
            // summary is already in its text and its original opens above.
            if let Some(reference) = full
                .source_ref
                .as_ref()
                .filter(|_| !timeline_ref.is_automatic())
            {
                c = c
                    .push(quiet("수집 원본 · 변경되지 않는 근거"))
                    .push(text(reference).size(size::TINY));
                if full.source_body.trim() != full.body.trim() {
                    c = c.push(text(&full.source_body).size(size::NOTE));
                }
            }
            c = c.push(control(
                "기록 수정",
                Message::EditForm(Form::entry(full.clone())),
            ));
        } else if let Some(error) = app.entry_errors.get(&entry.id) {
            c = c.push(text(error).size(size::NOTE));
        } else {
            c = c
                .push(quiet(reference_line(&entry.date, current)))
                .push(quiet("원문 불러오는 중…"));
        }
    }
    container(c)
        .padding(10)
        .width(Length::Fill)
        .style(theme::surface)
        .into()
}

pub(crate) fn more(app: &App) -> Element<'_, Message> {
    let b = control(
        format!("기록 더 보기 · {}개", app.snapshot.entries.len()),
        Message::More,
    );
    if app.paging {
        quiet("기록 불러오는 중…")
    } else {
        b.into()
    }
}

/// Consecutive records of one date, in the list's own newest-first order.
pub(crate) fn date_groups(entries: &[EntrySummary]) -> Vec<(&str, &[EntrySummary])> {
    let mut groups: Vec<(&str, &[EntrySummary])> = Vec::new();
    let mut start = 0;
    for index in 1..=entries.len() {
        if index == entries.len() || entries[index].date != entries[start].date {
            groups.push((entries[start].date.as_str(), &entries[start..index]));
            start = index;
        }
    }
    groups
}

/// Every record of a date in the current list's scope, never fewer than the
/// rows already listed.
pub(crate) fn date_total(app: &App, date: &str, shown: u32) -> u32 {
    app.snapshot
        .entry_totals
        .get(date)
        .copied()
        .unwrap_or(shown)
        .max(shown)
}

/// A date heading of the project screen: "11월 24일 (화)", with the year when it is not
/// `this_year`. A value that is not a date is shown as it is.
pub(crate) fn date_heading(date: &str, this_year: i32) -> String {
    let Ok(day) = NaiveDate::parse_from_str(date, "%Y-%m-%d") else {
        return date.to_owned();
    };
    let weekday = WEEKDAYS[day.weekday().num_days_from_sunday() as usize];
    if day.year() == this_year {
        format!("{}월 {}일 ({weekday})", day.month(), day.day())
    } else {
        format!(
            "{}년 {}월 {}일 ({weekday})",
            day.year(),
            day.month(),
            day.day()
        )
    }
}
