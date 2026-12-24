//! The diary window's screens, in files under `views/` (the three short lists, 날짜
//! 미정, 노트 and 검색 결과, share `lists.rs`). This file picks what a
//! window shows and draws each screen's toolbar; the frame around it is `shell.rs`.
use crate::app::{App, Message, Page};
use crate::editor::{Confirmation, Kind};
use crate::theme;
use crate::theme::size;
use iced::widget::{button, column, container, row, space, stack, text, Row};
use iced::{window, Element, Length};

pub(crate) mod editor;
mod lists;
mod parts;
pub(crate) mod project;
pub(crate) mod records;
mod settings;
mod week;

pub(crate) use editor::editor_view;
pub(crate) use lists::{notes, search_results, tasks};
pub(crate) use parts::{
    control, kind_label, preview, quiet, subtitle, title, EDITOR_SIZE, WEEKDAYS,
};
use parts::{modal, panel};
use project::project_picker;
pub(crate) use project::projects;
pub(crate) use records::records;
use settings::settings_sections;
pub(crate) use settings::{settings, SETTINGS_SCROLL};
pub(crate) use week::week;

pub fn view(app: &App, id: window::Id) -> Element<'_, Message> {
    if app.widget_ui.jump.as_ref().is_some_and(|j| j.window == id) {
        return crate::month_jump::view(app);
    }
    if Some(id) == app.widget {
        return crate::desktop_widget::view(app);
    }
    let quick = Some(id) == app.quick_window;
    let base = if quick {
        crate::quick_editor::view(app)
    } else {
        crate::shell::view(app)
    };
    if app.categories.open && !quick {
        return modal(base, crate::category_ui::view(app), None, true);
    }
    if app.calendar.detail.is_some() && app.calendar.detail_quick == quick {
        return modal(
            base,
            crate::calendar_ui::detail_view(app),
            Some(crate::calendar_ui::message(
                crate::calendar_ui::Action::CloseDetail,
            )),
            true,
        );
    }
    // Cards stay under the editor opened from one of them, and are shown
    // again when it closes.
    let cards = app
        .calendar
        .group
        .as_ref()
        .is_some_and(|g| g.quick == quick);
    if cards && !(app.editor.is_some() && app.editor_in_quick == quick) {
        return modal(
            base,
            crate::calendar_ui::group_view(app),
            Some(crate::calendar_ui::message(
                crate::calendar_ui::Action::CloseGroup,
            )),
            true,
        );
    }
    if let Some(editor) = app.editor.as_ref().filter(|_| app.editor_in_quick == quick) {
        // This child stays at the same tree path both with and without the
        // confirmation. Retain cursor/selection/scroll and freeze its input.
        let editor_layer = crate::frozen::frozen(
            if quick {
                container(panel(editor_view(app), true))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(theme::root)
                    .into()
            } else {
                modal(base, editor_view(app), Some(Message::CloseEditor), true)
            },
            editor.confirmation.is_some(),
        );
        if let Some(confirmation) = editor.confirmation {
            let (question, explanation, action, label) = match confirmation {
                Confirmation::Discard(_) => (
                    "저장하지 않고 닫을까요?",
                    "작성 중인 변경이 사라집니다.",
                    Message::Discard,
                    "저장하지 않고 닫기",
                ),
                Confirmation::Delete => (
                    "이 항목을 삭제할까요?",
                    if editor.form.kind == Kind::Project {
                        "연결된 기록은 프로젝트 없이 보존됩니다."
                    } else {
                        "삭제한 항목은 되돌릴 수 없습니다."
                    },
                    Message::ConfirmDelete,
                    "삭제 확인",
                ),
            };
            let mut panel =
                column![title(question), text(explanation).size(size::BODY)].spacing(18);
            if !editor.error.is_empty() {
                panel = panel.push(text(&editor.error).style(theme::danger));
            }
            let controls = if editor.saving {
                row![quiet("처리 중…")]
            } else {
                row![
                    control("계속 작성", Message::Keep),
                    button(text(label).size(size::CONTROL))
                        .style(button::danger)
                        .on_press(action)
                ]
                .spacing(12)
            };
            let confirmation_layer = modal(
                space().width(Length::Fill).height(Length::Fill).into(),
                panel.push(controls).into(),
                None,
                false,
            );
            return stack![editor_layer, confirmation_layer].into();
        }
        return stack![editor_layer].into();
    }
    base
}

pub(crate) fn actions(app: &App) -> Element<'_, Message> {
    let mut actions = Row::new().spacing(6);
    match app.page {
        Page::Week => {
            actions = actions
                .push(control("‹", Message::Week(-1)))
                .push(control("›", Message::Week(1)))
                .push(control("월로 돌아가기", Message::Navigate(Page::Month)))
                .push(control(
                    "카테고리",
                    crate::category_ui::msg(crate::category_ui::Action::Open),
                ))
                .push(control("+ 일정", Message::New(Kind::Event, None)));
        }
        Page::Projects => {
            actions = actions
                .push(project_picker(app))
                .push(control("+ 프로젝트", Message::New(Kind::Project, None)))
                .push(control("+ 기록", Message::New(Kind::Entry, None)));
        }
        Page::Records => actions = actions.push(control("+ 기록", Message::New(Kind::Entry, None))),
        Page::Tasks => {
            actions = actions.push(control(
                "+ 일정",
                Message::New(Kind::Task, Some(String::new())),
            ))
        }
        Page::Notes => actions = actions.push(control("+ 메모", Message::New(Kind::Note, None))),
        Page::Settings => return settings_sections(app).wrap().into(),
        // The shell draws the month toolbar itself.
        Page::Month => {}
    }
    actions.wrap().into()
}
