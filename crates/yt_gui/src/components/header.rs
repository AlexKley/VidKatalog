use iced::widget::{button, container, row, space, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::search_input_id;
use crate::message::Message;
use crate::state::SearchMode;
use crate::theme::{self, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE};

pub struct HeaderProps<'a> {
    pub db_display_path: &'a str,
    pub db_connected: bool,
    pub search_mode: SearchMode,
    pub search_query: &'a str,
    pub youtube_searching: bool,
    pub total_videos: usize,
    pub ai_keys_count: usize,
    pub is_exporting_json: bool,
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

    let mode_toggle = row![
        button(text("Local").size(TEXT_META))
            .on_press(Message::SetSearchMode(SearchMode::Local))
            .padding([7, 10])
            .style(if props.search_mode == SearchMode::Local {
                theme::primary_button_style
            } else {
                theme::secondary_button_style
            }),
        button(text("YouTube").size(TEXT_META))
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
        SearchMode::Local => "Buscar na biblioteca (título, canal, #tag, notas)... (Ctrl+F)",
        SearchMode::YouTube => "Buscar vídeos no YouTube... (Enter para pesquisar)",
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
                    "Buscando..."
                } else {
                    "Buscar"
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

    let ai_keys_button = button(
        text(if props.ai_keys_count == 0 {
            "Chaves IA"
        } else {
            "Chaves IA ✓"
        })
        .size(TEXT_META)
        .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::OpenAiKeysModal)
    .padding([8, 10])
    .style(theme::secondary_button_style);

    let export_json_button = button(
        text(if props.is_exporting_json {
            "Exportando..."
        } else {
            "Exportar JSON"
        })
        .size(TEXT_META),
    )
    .on_press_maybe(
        (props.db_connected && !props.is_exporting_json).then_some(Message::ExportLibraryJson),
    )
    .padding([8, 10])
    .style(theme::secondary_button_style);

    let add_url_button = button(
        text(if props.is_ingesting {
            "Importando..."
        } else {
            "+ URL"
        })
        .size(TEXT_BODY),
    )
    .on_press_maybe((!props.is_ingesting).then_some(Message::OpenAddUrlModal))
    .padding([8, 12])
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
        space::horizontal().width(Length::Fixed(4.0)),
        search_group,
        ai_keys_button,
        export_json_button,
        add_url_button,
        count_badge,
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(content)
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::top_bar_style)
        .into()
}
