//! The pieces every screen is made of: texts, buttons, boxes and the dialog frame.
//! Changing one here changes it on every screen.
use crate::app::{App, Message};
use crate::theme;
use crate::theme::size;
use iced::widget::{button, container, mouse_area, opaque, space, stack, text, Row};
use iced::{Alignment, Color, Element, Length, Theme};

pub(crate) fn title<'a>(value: impl Into<String>) -> Element<'a, Message> {
    text(value.into()).size(size::TITLE).into()
}

/// A heading inside a settings section, one step below `title`.
pub(crate) fn subtitle<'a>(value: impl Into<String>) -> Element<'a, Message> {
    text(value.into()).size(size::SUBTITLE).into()
}

pub(crate) fn quiet<'a>(value: impl Into<String>) -> Element<'a, Message> {
    text(value.into())
        .size(size::NOTE)
        .style(theme::muted)
        .into()
}

pub(crate) fn control<'a>(
    label: impl Into<String>,
    message: Message,
) -> iced::widget::Button<'a, Message> {
    button(text(label.into()).size(size::CONTROL))
        .padding([7, 10])
        .style(theme::secondary)
        .on_press(message)
}

/// "label ● state": a coloured dot for on or off and the state in words. A blank
/// label leaves only the dot and the state.
pub(super) fn status<'a>(
    app: &App,
    label: &'a str,
    on: bool,
    state: impl Into<String>,
) -> Element<'a, Message> {
    let p = theme::palette(app.preferences.theme);
    let mut line = Row::new().spacing(6).align_y(Alignment::Center);
    if !label.is_empty() {
        line = line.push(text(label).size(size::CONTROL));
    }
    line.push(
        text("●")
            .size(size::DOT)
            .color(if on { p.green } else { p.muted }),
    )
    .push(text(state.into()).size(size::CONTROL))
    .into()
}

pub(super) fn paper<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(paper_style)
        .into()
}

pub(super) fn graph_paper<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::surface)
        .into()
}

fn paper_style(theme: &Theme) -> container::Style {
    theme::surface(theme)
}

pub(crate) const EDITOR_SIZE: iced::Size = iced::Size::new(650.0, 560.0);

// Shared form surface: widget quick window and diary modal use one template.
pub(super) fn panel<'a>(content: Element<'a, Message>, editor: bool) -> Element<'a, Message> {
    let mut surface = container(content)
        .padding(22)
        .width(EDITOR_SIZE.width)
        .style(paper_style);
    if editor {
        surface = surface.height(EDITOR_SIZE.height);
    }
    opaque(mouse_area(surface).on_scroll(|_| Message::Ignore)).into()
}

pub(super) fn modal<'a>(
    base: Element<'a, Message>,
    content: Element<'a, Message>,
    backdrop: Option<Message>,
    editor: bool,
) -> Element<'a, Message> {
    let shade = mouse_area(
        container(space())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| {
                container::Style::default().background(Color::from_rgba(0.02, 0.03, 0.05, 0.62))
            }),
    )
    .on_press(backdrop.unwrap_or(Message::Ignore))
    .on_scroll(|_| Message::Ignore);
    let box_ = panel(content, editor);
    stack![
        base,
        shade,
        container(box_)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
    ]
    .into()
}

pub(crate) const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

pub(super) const KIND_LABELS: [&str; 7] = [
    "자유 노트",
    "설계 경험",
    "개발 기록",
    "트러블슈팅",
    "Git 커밋",
    "근거 요약",
    "포트폴리오 초안",
];

pub(super) const KIND_VALUES: [&str; 7] = [
    "note",
    "design",
    "development",
    "troubleshooting",
    "commit",
    "summary",
    "portfolio",
];

pub(crate) fn kind_label(value: &str) -> &'static str {
    KIND_VALUES
        .iter()
        .position(|v| *v == value)
        .map(|i| KIND_LABELS[i])
        .unwrap_or("기록")
}

pub(crate) fn preview(value: &str, limit: usize) -> String {
    let mut chars = value.chars();
    let mut shortened: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        shortened.push('…');
    }
    shortened
}
