//! The form that writes and edits every kind of item.
use super::parts::{control, kind_label, quiet, title, KIND_LABELS, KIND_VALUES};
use super::project::ProjectChoice;
use crate::app::{App, Field, Message};
use crate::editor::{EditorPicker, Kind};
use crate::theme;
use crate::theme::size;
use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, space, text, text_editor,
    text_input, Row,
};
use iced::{Alignment, Element, Length};

pub(crate) fn editor_view(app: &App) -> Element<'_, Message> {
    let e = app.editor.as_ref().unwrap();
    let form = &e.form;
    let input =
        |label: &'static str, value: &str, field: fn(String) -> Field| -> Element<'_, Message> {
            column![
                quiet(label),
                text_input(label, value)
                    .on_input(move |v| Message::Field(field(v)))
                    .padding(8)
                    .size(size::BODY)
            ]
            .spacing(5)
            .into()
        };
    let mut fields = column![column![
        quiet("제목"),
        text_input("제목", &form.title)
            .id("editor-title")
            .on_input(|s| Message::Field(Field::Title(s.chars().take(200).collect())))
            .padding(8)
    ]
    .spacing(5)]
    .spacing(12);
    {
        let editor = text_editor(&e.content)
            .id("editor-body")
            .height(140)
            .placeholder("생각과 기록을 자유롭게 적어 보세요.")
            .on_action(Message::Body)
            .key_binding(editor_binding);
        fields = fields
            .push(quiet(if form.kind == Kind::Project {
                "프로젝트 설명"
            } else {
                "본문"
            }))
            .push(editor)
            .push(quiet("Ctrl+Z / Ctrl+Y · 최근 편집 32회 복원"));
    }
    if matches!(form.kind, Kind::Entry | Kind::Event | Kind::Task) {
        use crate::date_choices::Part;
        let picker = match &e.picker {
            Some(EditorPicker::Date(picker)) => Some(picker),
            _ => None,
        };
        let mut date = column![
            quiet(if form.kind == Kind::Task {
                "날짜 (선택, YYYY-MM-DD)"
            } else {
                "날짜 (YYYY-MM-DD)"
            }),
            row![
                crate::date_input::input(&form.date, app.editor_date_context()),
                button(crate::icons::icon(crate::icons::Icon::Calendar))
                    .style(theme::secondary)
                    .padding(8)
                    .on_press(if picker.is_some_and(|p| p.part == Part::Day) {
                        Message::DismissEditorPicker
                    } else {
                        Message::DatePicker(Part::Day)
                    })
            ]
            .spacing(4)
            .align_y(Alignment::Center)
        ]
        .spacing(5);
        if let Some(picker) = picker {
            date = date.push(picker.view());
            fields = fields.push(crate::frozen::dismiss_on_outside_press(
                date.into(),
                Message::DismissDatePicker,
            ));
        } else {
            fields = fields.push(date);
        }
    }
    if form.kind == Kind::Entry {
        let choices: Vec<_> = app
            .snapshot
            .categories
            .iter()
            .filter(|c| c.id != timeschedule_core::calendar::SCHEDULE_CATEGORY)
            .map(|c| ProjectChoice {
                id: Some(c.id.clone()),
                title: c.name.clone(),
            })
            .collect();
        let selected = choices
            .iter()
            .find(|c| c.id.as_deref() == Some(&form.category_id))
            .cloned();
        fields = fields.push(column![
            quiet("카테고리"),
            pick_list(choices, selected, |c| Message::Field(Field::Category(
                c.id.unwrap()
            )))
        ]);
        fields = fields.push(input(
            "짧은 작업명 (달력 표시용, 선택)",
            &form.short_title,
            Field::ShortTitle,
        ));
        // Only a hand-written record takes a typed time; a collected Git or
        // automatic record keeps its source time.
        if form.takes_manual_time() {
            fields = fields.push(input(
                "기록 시각 (한국시간 24시간제 HH:mm, 비우면 미상)",
                &form.time,
                Field::Time,
            ));
        }
    }
    if form.kind == Kind::Project {
        fields = fields.push(input(
            "짧은 프로젝트명 (달력 표시용, 선택)",
            &form.project_short_name,
            Field::ProjectShortName,
        ));
    }
    if form.kind == Kind::Entry {
        let choices: Vec<_> = std::iter::once(ProjectChoice {
            id: None,
            title: "프로젝트 없음".into(),
        })
        .chain(app.snapshot.projects.iter().map(|p| ProjectChoice {
            id: Some(p.id.clone()),
            title: p.title.clone(),
        }))
        .collect();
        let selected = choices.iter().find(|p| p.id == form.project_id).cloned();
        fields = fields.push(
            row![
                column![
                    quiet("기록 종류"),
                    pick_list(KIND_LABELS, Some(kind_label(&form.entry_kind)), |label| {
                        Message::Field(Field::EntryKind(
                            KIND_VALUES[KIND_LABELS.iter().position(|x| *x == label).unwrap()]
                                .into(),
                        ))
                    })
                ]
                .spacing(5),
                column![
                    quiet("프로젝트"),
                    pick_list(choices, selected, |choice| Message::Field(Field::Project(
                        choice.id
                    )))
                ]
                .spacing(5)
            ]
            .spacing(10),
        );
    }
    if matches!(form.kind, Kind::Event | Kind::Task) {
        fields = fields.push(
            checkbox(form.all_day)
                .label("하루 종일")
                .on_toggle(|v| Message::Field(Field::AllDay(v))),
        );
        if !form.all_day {
            fields = fields.push(crate::time_input::view(
                &form.start,
                &form.end,
                e.time_picker(),
            ));
        }
    }
    if matches!(form.kind, Kind::Event | Kind::Task) {
        fields = fields.push(
            checkbox(form.completed)
                .label("완료")
                .on_toggle(|v| Message::Field(Field::Completed(v))),
        );
    }
    if form.kind == Kind::Entry {
        fields = fields.push(input(
            "출처 링크 (http 또는 https)",
            &form.source_url,
            Field::Source,
        ));
    }
    if form.kind == Kind::Project {
        // The button sits beside the field. The editor is at least 650 px wide, which
        // leaves the field room for a path.
        fields = fields.push(
            column![
                quiet("로컬 Git 저장소 경로"),
                row![
                    text_input("로컬 Git 저장소 경로", &form.repo_path)
                        .on_input(|v| Message::Field(Field::Repo(v)))
                        .padding(8)
                        .size(size::BODY)
                        .width(Length::Fill),
                    button(text("폴더 찾기").size(size::CONTROL))
                        .padding([8, 10])
                        .style(theme::secondary)
                        .on_press_maybe((!e.picking_repo).then_some(Message::PickRepoFolder))
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            ]
            .spacing(5),
        );
        fields = fields.push(
            column![
                quiet("GitHub 저장소 링크"),
                text_input("https://github.com/<소유자>/<저장소>", &form.github_url)
                    .on_input(|v| Message::Field(Field::GithubUrl(v)))
                    .padding(8)
                    .size(size::BODY)
                    .width(Length::Fill),
            ]
            .spacing(5),
        );
    }
    if !e.error.is_empty() {
        fields = fields.push(text(&e.error).size(size::CONTROL).style(theme::danger));
    }
    // Delete sits at the end of the form, away from the corner where the
    // detail view has `수정` and this view has `저장하기`.
    if form.id.is_some() && !e.saving {
        fields = fields.push(space().height(6)).push(row![
            space().width(Length::Fill),
            button(text(format!("이 {} 삭제", form.kind.label())).size(size::SMALL_CONTROL))
                .style(button::danger)
                .on_press(Message::Delete)
        ]);
    }
    let mut footer = Row::new().spacing(8).align_y(Alignment::Center);
    if e.saving {
        footer = footer.push(quiet("저장 중…"));
    } else {
        footer = footer
            .push(quiet(if e.dirty() { "미저장 변경" } else { "" }))
            .push(space().width(Length::Fill))
            .push(control("취소", Message::CloseEditor))
            .push(button(text("저장하기").size(size::BODY)).on_press(Message::Save));
    }
    column![
        row![
            title(format!(
                "{} {}",
                form.kind.label(),
                if form.id.is_some() {
                    "수정"
                } else {
                    "추가"
                }
            )),
            space().width(Length::Fill),
            button("×")
                .style(theme::text_button)
                .on_press(Message::CloseEditor)
        ],
        scrollable(
            container(fields)
                .id("editor-focus-fields")
                .width(Length::Fill)
        )
        .id(format!("editor-fields-{}", e.generation))
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill),
        footer
    ]
    .spacing(14)
    .height(Length::Fill)
    .into()
}

fn editor_binding(key: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if matches!(key.status, text_editor::Status::Focused { .. }) && key.modifiers.command() {
        match key.key.to_latin(key.physical_key) {
            Some('z') => {
                return Some(text_editor::Binding::Custom(if key.modifiers.shift() {
                    Message::Redo
                } else {
                    Message::Undo
                }))
            }
            Some('y') => return Some(text_editor::Binding::Custom(Message::Redo)),
            _ => {}
        }
    }
    text_editor::Binding::from_key_press(key)
}
