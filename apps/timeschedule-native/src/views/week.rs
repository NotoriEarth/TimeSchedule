//! 주간: seven days on one page.
use super::parts::{control, graph_paper, quiet, WEEKDAYS};
use super::records::more;
use crate::app::{App, Message};
use crate::editor::Kind;
use crate::theme;
use crate::theme::size;
use chrono::{Datelike, Duration, NaiveDate};
use iced::widget::{button, column, mouse_area, row, scrollable, space, text, Column};
use iced::{Alignment, Element, Length};

pub(crate) fn week(app: &App) -> Element<'_, Message> {
    let mut overview = column![
        text("WEEKLY").size(size::NOTE).style(theme::muted),
        text(format!("{}월", app.week.month()))
            .size(size::WEEK_MONTH)
            .style(theme::accent),
        quiet(format!(
            "{} — {}",
            app.week.format("%m.%d"),
            (app.week + Duration::days(6)).format("%m.%d")
        )),
        space().height(12),
        text("이번 주의 계획과 기록").size(size::LEAD),
        quiet("제목을 눌러 상세 보기\n날짜 칸 안에서 스크롤")
    ]
    .spacing(10);
    if app.more {
        overview = overview.push(more(app));
    }
    column![
        row![
            graph_paper(overview.into()),
            day(app, app.week),
            day(app, app.week + Duration::days(1)),
            day(app, app.week + Duration::days(2))
        ]
        .spacing(3)
        .height(Length::Fill),
        row![
            day(app, app.week + Duration::days(3)),
            day(app, app.week + Duration::days(4)),
            day(app, app.week + Duration::days(5)),
            day(app, app.week + Duration::days(6))
        ]
        .spacing(3)
        .height(Length::Fill)
    ]
    .spacing(3)
    .height(Length::Fill)
    .into()
}

fn day(app: &App, date: NaiveDate) -> Element<'_, Message> {
    let key = date.to_string();
    let mut items = Column::new().spacing(8);
    if let Some(day) = app.snapshot.days.iter().find(|d| d.date == key) {
        for item in &day.items {
            items = items.push(crate::calendar_ui::item_view(
                app,
                item,
                size::CONTROL,
                false,
            ));
        }
        if day.completed > 0 || day.total > day.items.len() as u32 {
            items = items.push(control(
                format!("전체 {}개 · 완료 {}개", day.total, day.completed),
                Message::ManagerDate(date),
            ));
        }
    } else {
        items = items.push(quiet("오늘의 작은 기록을 남겨 보세요."));
    }
    let header = row![
        text(format!("{}", date.day())).size(size::WEEK_DAY),
        space().width(Length::Fill),
        text(format!(
            "{}요일",
            WEEKDAYS[date.weekday().num_days_from_sunday() as usize]
        ))
        .size(size::NOTE)
        .style(move |t| text::Style {
            color: Some(if date.weekday().num_days_from_sunday() == 0 {
                theme::colors(t).rose
            } else {
                theme::colors(t).muted
            })
        })
    ]
    .align_y(Alignment::Center);
    mouse_area(graph_paper(
        column![
            header,
            row![
                button(text("+ 일정").size(size::TINY))
                    .style(theme::text_button)
                    .on_press(Message::New(Kind::Event, Some(key.clone()))),
                button(text("+ 기록").size(size::TINY))
                    .style(theme::text_button)
                    .on_press(Message::New(Kind::Entry, Some(key.clone())))
            ]
            .spacing(3),
            scrollable(items)
                .id(format!("day-{key}"))
                .spacing(crate::calendar_ui::SCROLL_GAP)
                .height(Length::Fill)
        ]
        .spacing(7)
        .height(Length::Fill)
        .into(),
    ))
    .on_press(Message::SelectDay(date))
    .on_double_click(Message::New(Kind::Event, Some(key)))
    .into()
}
