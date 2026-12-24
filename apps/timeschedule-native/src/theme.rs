//! Shared native colors. No image assets or periodic rendering work.
use iced::{
    color,
    widget::{button, container, text},
    Border, Color, Theme,
};
use std::sync::LazyLock;
use timeschedule_desktop::preferences::AppTheme;

/// Every text size of the app, by what the text is for. A screen names one of these
/// instead of writing a number, so a size is changed here once for all its texts.
/// The day cells of the desktop widget are not here: the user sets those in 설정 › 위젯.
pub mod size {
    // Texts, largest first.
    /// The title of a screen or a dialog.
    pub const TITLE: f32 = 23.0;
    /// A heading inside a screen, and the title of a card.
    pub const SUBTITLE: f32 = 16.0;
    /// Text that names no size, among it the title and the body in the editor.
    pub const DEFAULT: f32 = 16.0;
    /// A line that leads into the text under it.
    pub const LEAD: f32 = 15.0;
    /// Text to read, what is typed into a field, and 저장하기.
    pub const BODY: f32 = 14.0;
    /// The text of a record that is opened in a list.
    pub const RECORD_BODY: f32 = 13.0;
    /// Buttons, rows of a list, and what a screen says about a state or an error.
    pub const CONTROL: f32 = 13.0;
    /// Buttons that stand back: on a card, in a small window, 월간 and 삭제.
    pub const SMALL_CONTROL: f32 = 12.0;
    /// The quiet lines beside those, and the labels over a field or a column.
    pub const NOTE: f32 = 12.0;
    /// The smallest buttons and references.
    pub const TINY: f32 = 11.0;

    // Texts that one place has, largest first.
    /// 주간: the month beside the week.
    pub const WEEK_MONTH: f32 = 32.0;
    /// 월간: the chosen day in the panel on the right.
    pub const DAY_HEADING: f32 = 26.0;
    /// 주간: the day number of each column.
    pub const WEEK_DAY: f32 = 25.0;
    /// The project a group of records belongs to.
    pub const GROUP_TITLE: f32 = 21.0;
    /// The day on top of the quick window.
    pub const QUICK_TITLE: f32 = 20.0;
    /// The question before a category is deleted.
    pub const QUESTION: f32 = 19.0;
    /// "TimeSchedule" on top of the menu.
    pub const APP_NAME: f32 = 17.0;
    /// The screens in the menu on the left.
    pub const MENU: f32 = 14.0;
    /// What is typed into the search box.
    pub const SEARCH: f32 = 12.0;
    /// The items in a day cell of the month.
    pub const MONTH_CELL: f32 = 12.0;

    // Marks of one character.
    /// ⠿, ↑ and ↓.
    pub const GLYPH_LARGE: f32 = 20.0;
    /// +, ↻, □ and ✓.
    pub const GLYPH: f32 = 18.0;
    /// The ● of the AI connections in the settings.
    pub const MCP_DOT: f32 = 14.0;
    /// The ● before a state.
    pub const DOT: f32 = 11.0;
    /// The ● on a project card.
    pub const CARD_DOT: f32 = 10.0;
    /// The arrow in a time field.
    pub const INPUT_ARROW: f32 = 10.0;

    // The frame of the desktop widget.
    /// The year and the month.
    pub const WIDGET_HEADING: f32 = 24.0;
    /// The same in a widget narrower than 420.
    pub const WIDGET_HEADING_NARROW: f32 = 20.0;
    pub const WIDGET_GRIP: f32 = 18.0;
    pub const WIDGET_BUTTON: f32 = 12.0;
    pub const WIDGET_LABEL: f32 = 11.0;
    pub const WIDGET_TODAY: f32 = 9.0;
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub raised: Color,
    pub text: Color,
    pub muted: Color,
    pub line: Color,
    pub accent: Color,
    pub selected: Color,
    pub on_accent: Color,
    pub green: Color,
    pub blue: Color,
    pub rose: Color,
    pub amber: Color,
    pub danger: Color,
}

pub const MIDNIGHT: Colors = Colors {
    background: color!(0x1B1D22),
    sidebar: color!(0x16181D),
    surface: color!(0x20232A),
    raised: color!(0x282C35),
    text: color!(0xE9E9EE),
    muted: color!(0xA1A5B2),
    line: color!(0x343945),
    accent: color!(0xB5A4E9),
    selected: color!(0x343044),
    on_accent: color!(0x211B30),
    green: color!(0x96D9BE),
    blue: color!(0xA4BCFF),
    rose: color!(0xEEA6C3),
    amber: color!(0xE5C48F),
    danger: color!(0xF29AAB),
};
pub const PORCELAIN: Colors = Colors {
    background: color!(0xFFFFFF),
    sidebar: color!(0xF4F6FA),
    surface: color!(0xFAFBFD),
    raised: color!(0xF0F3F8),
    text: color!(0x202632),
    muted: color!(0x626F81),
    line: color!(0xDFE4ED),
    accent: color!(0x4263EB),
    selected: color!(0xE9EDFF),
    on_accent: Color::WHITE,
    green: color!(0x276C52),
    blue: color!(0x315DCC),
    rose: color!(0xA9416F),
    amber: color!(0x875A20),
    danger: color!(0xB42C4B),
};

pub fn palette(mode: AppTheme) -> Colors {
    match mode {
        AppTheme::Midnight => MIDNIGHT,
        AppTheme::Porcelain => PORCELAIN,
    }
}
pub fn colors(theme: &Theme) -> Colors {
    if theme.extended_palette().is_dark {
        MIDNIGHT
    } else {
        PORCELAIN
    }
}
fn make_theme(mode: AppTheme) -> Theme {
    let p = palette(mode);
    Theme::custom(
        match mode {
            AppTheme::Midnight => "Midnight",
            AppTheme::Porcelain => "Porcelain",
        },
        iced::theme::Palette {
            background: p.background,
            text: p.text,
            primary: p.accent,
            success: p.green,
            warning: p.amber,
            danger: p.danger,
        },
    )
}
pub fn iced_theme(mode: AppTheme) -> Theme {
    static DARK: LazyLock<Theme> = LazyLock::new(|| make_theme(AppTheme::Midnight));
    static LIGHT: LazyLock<Theme> = LazyLock::new(|| make_theme(AppTheme::Porcelain));
    match mode {
        AppTheme::Midnight => DARK.clone(),
        AppTheme::Porcelain => LIGHT.clone(),
    }
}
pub fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(colors(theme).muted),
    }
}
pub fn accent(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(colors(theme).accent),
    }
}
pub fn danger(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(colors(theme).danger),
    }
}
pub fn surface(theme: &Theme) -> container::Style {
    let p = colors(theme);
    container::Style::default()
        .background(p.surface)
        .color(p.text)
        .border(Border {
            color: p.line,
            width: 1.0,
            radius: 8.0.into(),
        })
}
pub fn root(theme: &Theme) -> container::Style {
    let p = colors(theme);
    container::Style::default()
        .background(p.background)
        .color(p.text)
}
pub fn sidebar(theme: &Theme) -> container::Style {
    let p = colors(theme);
    container::Style::default()
        .background(p.sidebar)
        .color(p.text)
}
pub fn inspector(theme: &Theme) -> container::Style {
    let p = colors(theme);
    container::Style::default()
        .background(p.surface)
        .color(p.text)
}
pub fn alert(theme: &Theme) -> container::Style {
    let p = colors(theme);
    container::Style::default()
        .background(p.danger.scale_alpha(0.12))
        .color(p.danger)
        .border(Border {
            radius: 6.0.into(),
            ..Default::default()
        })
}
pub fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let p = colors(theme);
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(if hovered { p.raised } else { p.surface }.into()),
        text_color: if status == button::Status::Disabled {
            p.muted
        } else {
            p.text
        },
        border: Border {
            color: p.line,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}
pub fn text_button(theme: &Theme, status: button::Status) -> button::Style {
    let p = colors(theme);
    button::Style {
        background: matches!(status, button::Status::Hovered | button::Status::Pressed)
            .then_some(p.raised.into()),
        text_color: if status == button::Status::Disabled {
            p.muted
        } else {
            p.text
        },
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}
pub fn primary(theme: &Theme, status: button::Status) -> button::Style {
    let p = colors(theme);
    let disabled = status == button::Status::Disabled;
    button::Style {
        background: Some(if disabled { p.raised } else { p.accent }.into()),
        text_color: if disabled { p.muted } else { p.on_accent },
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}
pub fn navigation(theme: &Theme, status: button::Status) -> button::Style {
    let p = colors(theme);
    button::Style {
        background: Some(p.selected.into()),
        text_color: p.accent,
        ..text_button(theme, status)
    }
}
