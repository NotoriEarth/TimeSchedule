//! 설정: four sections, one on show at a time.
use super::parts::{control, paper, quiet, subtitle, title};
use crate::app::{App, Message, NativeAction, SettingsSection};
use crate::theme;
use crate::theme::size;
use iced::widget::{column, container, row, scrollable, space, text, Row};
use iced::{Alignment, Element, Length};
use timeschedule_desktop::preferences::{AppTheme, DailyRecordMode};

/// The id of the settings screen's scroll, which each section opens at its top.
pub(crate) const SETTINGS_SCROLL: &str = "settings-page";

/// The settings screen shows one section at a time, picked by the toolbar buttons.
pub(crate) fn settings(app: &App) -> Element<'_, Message> {
    let section = app.settings_section;
    let body = match section {
        SettingsSection::General => settings_general(app),
        SettingsSection::Records => settings_records(app),
        SettingsSection::Widget => settings_widget(app),
        SettingsSection::Mcp => settings_mcp(app),
    };
    scrollable(paper(column![title(section.label()), body].spacing(15)))
        .id(SETTINGS_SCROLL)
        .spacing(crate::calendar_ui::SCROLL_GAP)
        .height(Length::Fill)
        .into()
}

/// The extra room above each settings section title.
const SECTION_GAP: f32 = 10.0;

/// The four section buttons in the settings toolbar, the open one highlighted.
pub(super) fn settings_sections(app: &App) -> Row<'_, Message> {
    let mut sections = Row::new().spacing(6);
    for section in SettingsSection::ALL {
        sections = sections.push(
            control(section.label(), Message::SettingsSection(section)).style(
                if app.settings_section == section {
                    theme::primary
                } else {
                    theme::secondary
                },
            ),
        );
    }
    sections
}

fn settings_general(app: &App) -> Element<'_, Message> {
    column![
        subtitle("화면 모드"),
        theme_choice(app),
        quiet("선택한 모드는 다음 실행에도 유지됩니다."),
        space().height(SECTION_GAP),
        subtitle("내 컴퓨터에 보관하는 다이어리"),
        quiet("데이터 저장 위치"),
        text(app.data_dir.display().to_string()).size(size::BODY),
        space().height(SECTION_GAP),
        subtitle("창 닫기"),
        quiet(
            "상세창 X는 트레이로 숨깁니다. 완전 종료는 왼쪽 앱 종료 또는 트레이 메뉴를 사용하세요."
        ),
        space().height(SECTION_GAP),
        quiet(format!("TimeSchedule {}", env!("CARGO_PKG_VERSION"))),
    ]
    .spacing(15)
    .into()
}

/// The two screen modes, the one in use highlighted.
fn theme_choice(app: &App) -> Element<'_, Message> {
    let choice = |label: &'static str, mode: AppTheme| {
        control(label, Message::SetTheme(mode)).style(if app.preferences.theme == mode {
            theme::primary
        } else {
            theme::secondary
        })
    };
    row![
        choice("어두운 모드", AppTheme::Midnight),
        choice("밝은 모드", AppTheme::Porcelain),
    ]
    .spacing(6)
    .into()
}

fn settings_records(app: &App) -> Element<'_, Message> {
    column![
        subtitle("하루 정리 만드는 방식"),
        daily_mode_choice(app),
        quiet(match app.preferences.daily_record {
            DailyRecordMode::Button => "월간 다이어리에서 날짜를 고른 뒤 ‘하루 정리 만들기’를 누를 때만 만듭니다. 모델 사용량은 누를 때만 씁니다.",
            DailyRecordMode::Auto => "앱을 켤 때와 켜 둔 동안 한 시간마다, 최근 7일 가운데 끝난 날의 하루 정리를 만듭니다. 오늘은 만들지 않습니다. 대화가 바뀌지 않은 날은 모델을 부르지 않습니다.",
        }),
        quiet("채팅 자동 수집을 켠 프로젝트의 대화로 만듭니다."),
        space().height(SECTION_GAP),
        crate::model_ui::model_choice(app),
        space().height(SECTION_GAP),
        crate::model_ui::usage(app),
        space().height(SECTION_GAP),
        subtitle("문서 저장소와 외부 연결"),
        text("개발 기록은 독립된 TimeScheduleData 문서 저장소에 먼저 보관합니다. 모바일·서버 동기화는 아직 제공하지 않습니다. 다이어리와 문서의 수동 편집은 자동 동기화하지 않습니다.").size(size::BODY),
    ]
    .spacing(15)
    .into()
}

/// The two ways of making daily records, the chosen one highlighted.
fn daily_mode_choice(app: &App) -> Element<'_, Message> {
    let choice = |label: &'static str, mode: DailyRecordMode| {
        let chosen = app.preferences.daily_record == mode;
        control(label, Message::SetDailyMode(mode)).style(if chosen {
            theme::primary
        } else {
            theme::secondary
        })
    };
    row![
        choice("버튼으로 만들기", DailyRecordMode::Button),
        choice("자동으로 만들기", DailyRecordMode::Auto),
    ]
    .spacing(6)
    .into()
}

fn settings_widget(app: &App) -> Element<'_, Message> {
    // Keep controls and scroll content mounted during native requests.
    let enabled = !app.native_busy;
    let native_control = |label: &str, action| {
        control(label, Message::Native(action))
            .on_press_maybe(enabled.then_some(Message::Native(action)))
    };
    column![
        subtitle("표시와 위치"),
        scrollable(text(app.widget_status_text()).size(size::CONTROL))
            .id("widget-connection-status")
            .height(52)
            .width(Length::Fill),
        container(quiet(if app.native_busy {
            "Windows 작업 중…"
        } else {
            " "
        }))
        .height(20)
        .width(Length::Fill),
        row![
            native_control(
                if app.preferences.widget_visible && app.widget_attached {
                    "위젯 숨기기"
                } else {
                    "위젯 표시"
                },
                if app.preferences.widget_visible && app.widget_attached {
                    NativeAction::Hide
                } else {
                    NativeAction::Show
                }
            ),
            native_control("위젯 위치 복구", NativeAction::Recover),
            native_control(
                if app.preferences.widget_locked {
                    "잠금 해제"
                } else {
                    "위치 잠금"
                },
                NativeAction::Lock(!app.preferences.widget_locked)
            )
        ]
        .spacing(6),
        crate::widget_settings::view(app),
    ]
    .spacing(15)
    .into()
}

fn settings_mcp(app: &App) -> Element<'_, Message> {
    let open = app
        .mcp_advanced
        .unwrap_or_else(|| crate::mcp_setup_ui::advanced_needed(&app.mcp_setup));
    let advanced = row![
        subtitle("고급"),
        quiet("인증 토큰 · AI 연결 도우미"),
        space().width(Length::Fill),
        control(
            if open { "접기" } else { "펼치기" },
            Message::McpAdvanced(!open)
        ),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    let mut c = column![
        subtitle("로컬 일정 MCP"),
        crate::mcp_setup_ui::server_line(&app.mcp_status, app.mcp_endpoint().is_some()),
        row![
            control("MCP 켜기", Message::SetMcpEnabled(true)).on_press_maybe(
                app.can_set_mcp(true)
                    .then_some(Message::SetMcpEnabled(true))
            ),
            control("MCP 끄기", Message::SetMcpEnabled(false)).on_press_maybe(
                app.can_set_mcp(false)
                    .then_some(Message::SetMcpEnabled(false))
            ),
        ]
        .spacing(6),
        quiet("끄면 Claude 중계도 종료됩니다. 다시 켠 뒤 AI 앱에서 재연결하세요."),
        crate::mcp_setup_ui::board(
            &app.mcp_setup,
            app.mcp_endpoint().is_some(),
            &app.mcp_clients(),
            chrono::Local::now()
        ),
        space().height(SECTION_GAP),
        advanced,
    ]
    .spacing(15);
    if open {
        c = c
            .push(crate::mcp_setup_ui::token_panel(&app.mcp_setup))
            .push(crate::mcp_setup_ui::view(&app.mcp_setup));
    }
    c.into()
}
