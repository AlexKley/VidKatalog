use iced::widget::{button, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::search_input_id;
use crate::message::Message;
use crate::theme::{self, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE};

pub struct HeaderProps<'a> {
    pub db_display_path: &'a str,
    pub db_connected: bool,
    pub search_query: &'a str,
    pub total_videos: usize,
    pub is_ingesting: bool,
}

pub fn view<'a>(props: HeaderProps<'a>) -> Element<'a, Message> {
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

    let db_indicator = container(
        row![
            text("●")
                .size(10.0)
                .color(if props.db_connected {
                    theme::STATUS_OK
                } else {
                    theme::FAVORITE_AMBER
                })
                .shaping(text::Shaping::Advanced),
            text(format!("LOCAL DB: {}", props.db_display_path))
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .style(if props.db_connected {
        theme::pill_ok_style
    } else {
        theme::pill_neutral_style
    });

    let search_input = text_input(
        "Buscar por título, canal ou notas... (Ctrl+F)",
        props.search_query,
    )
    .id(search_input_id())
    .on_input(Message::SearchChanged)
    .padding([8, 12])
    .size(TEXT_BODY)
    .width(Length::FillPortion(3))
    .style(theme::search_input_style);

    let mut search_group = row![search_input]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(3))
        .align_y(Alignment::Center);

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
            "Importando..."
        } else {
            "+ Adicionar URL"
        })
        .size(TEXT_BODY),
    )
    .on_press_maybe((!props.is_ingesting).then_some(Message::FocusQuickIngest))
    .padding([8, 14])
    .style(theme::primary_button_style);

    let count_badge = container(
        text(format!(
            "{} {}",
            props.total_videos,
            if props.total_videos == 1 {
                "vídeo"
            } else {
                "vídeos"
            }
        ))
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
    )
    .padding([6, 10])
    .style(theme::pill_neutral_style);

    let content = row![
        brand,
        db_indicator,
        space::horizontal().width(Length::Fixed(8.0)),
        search_group,
        add_url_button,
        count_badge,
    ]
    .spacing(SPACE_MD)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(content)
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::top_bar_style)
        .into()
}
