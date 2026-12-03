use iced::widget::{button, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};
use yt_core::I18n;

use crate::app::search_input_id;
use crate::message::Message;
use crate::state::SearchMode;
use crate::theme::{self, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE};

pub struct HeaderProps<'a> {
    pub i18n: &'a I18n,
    pub search_mode: SearchMode,
    pub search_query: &'a str,
    pub youtube_searching: bool,
    pub total_videos: usize,
    pub settings_menu_open: bool,
    pub is_ingesting: bool,
}

pub fn view<'a>(props: HeaderProps<'a>) -> Element<'a, Message> {
    let i18n = props.i18n;
    let brand_badge = container(
        text("▶")
            .size(TEXT_META)
            .color(theme::TEXT_PRIMARY)
            .shaping(text::Shaping::Advanced),
    )
    .padding([4, 8])
    .style(theme::pill_accent_style);

    let brand = row![
        brand_badge,
        text("BeyondYouTube")
            .size(TEXT_TITLE)
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center);

    let mode_toggle = row![
        button(text(i18n.t("header.mode_local")).size(TEXT_META))
            .on_press(Message::SetSearchMode(SearchMode::Local))
            .padding([7, 10])
            .style(if props.search_mode == SearchMode::Local {
                theme::primary_button_style
            } else {
                theme::secondary_button_style
            }),
        button(text(i18n.t("header.mode_youtube")).size(TEXT_META))
            .on_press(Message::SetSearchMode(SearchMode::YouTube))
            .padding([7, 10])
            .style(if props.search_mode == SearchMode::YouTube {
                theme::primary_button_style
            } else {
                theme::secondary_button_style
            }),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let placeholder = match props.search_mode {
        SearchMode::Local => i18n.t("header.search_local_placeholder"),
        SearchMode::YouTube => i18n.t("header.search_youtube_placeholder"),
    };

    let search_input = text_input(placeholder, props.search_query)
        .id(search_input_id())
        .on_input(Message::SearchChanged)
        .on_submit(Message::SubmitSearch)
        .padding([8, 12])
        .size(TEXT_BODY)
        .width(Length::Fill)
        .style(theme::search_input_style);

    let mut search_group = row![mode_toggle, search_input]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(3))
        .align_y(Alignment::Center);

    if props.search_mode == SearchMode::YouTube {
        search_group = search_group.push(
            button(
                text(if props.youtube_searching {
                    i18n.t("header.searching")
                } else {
                    i18n.t("header.search_button")
                })
                .size(TEXT_META),
            )
            .on_press_maybe(
                (!props.youtube_searching && !props.search_query.trim().is_empty())
                    .then_some(Message::SubmitSearch),
            )
            .padding([8, 12])
            .style(theme::primary_button_style),
        );
    }

    if !props.search_query.is_empty() {
        search_group = search_group.push(
            button(text("×").size(TEXT_BODY).shaping(text::Shaping::Advanced))
                .on_press(Message::ClearSearch)
                .padding([6, 10])
                .style(theme::icon_button_style),
        );
    }

    let add_url_button = button(
        text(if props.is_ingesting {
            i18n.t("header.importing")
        } else {
            i18n.t("header.add_url")
        })
        .size(TEXT_BODY),
    )
    .on_press_maybe((!props.is_ingesting).then_some(Message::OpenAddUrlModal))
    .padding([8, 14])
    .style(theme::primary_button_style);

    let count_badge = container(
        text(format!(
            "{} {}",
            props.total_videos,
            if props.total_videos == 1 {
                i18n.t("header.video_singular")
            } else {
                i18n.t("header.video_plural")
            }
        ))
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
    )
    .padding([6, 10])
    .style(theme::pill_neutral_style);

    let settings_label = if props.settings_menu_open {
        format!("⚙ {} ▴", i18n.t("header.settings"))
    } else {
        format!("⚙ {} ▾", i18n.t("header.settings"))
    };

    let settings_button = button(
        text(settings_label)
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ToggleSettingsMenu)
    .padding([8, 12])
    .style(theme::tag_chip_style(props.settings_menu_open));

    let help_button = button(
        text(format!("? {}", i18n.t("header.help")))
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::OpenHelpModal)
    .padding([8, 12])
    .style(theme::secondary_button_style);

    let content = row![
        brand,
        space::horizontal().width(Length::Fixed(8.0)),
        search_group,
        add_url_button,
        count_badge,
        settings_button,
        help_button,
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(content)
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::top_bar_style)
        .into()
}
