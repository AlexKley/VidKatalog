use std::sync::OnceLock;

use iced::widget::{button, container, image, row, space, text, text_input};
use iced::{Alignment, ContentFit, Element, Length};
use yt_core::I18n;

use crate::app::search_input_id;
use crate::message::Message;
use crate::state::SearchMode;
use crate::theme::{self, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META};

const LOGO_PT_BYTES: &[u8] = include_bytes!("../../../../assets/vidkatalog-logo-pt.png");
const LOGO_EN_BYTES: &[u8] = include_bytes!("../../../../assets/vidkatalog-logo-en.png");

fn use_pt_logo(locale_code: &str) -> bool {
    locale_code.to_ascii_lowercase().starts_with("pt")
}

fn logo_pt_handle() -> image::Handle {
    static HANDLE: OnceLock<image::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| image::Handle::from_bytes(LOGO_PT_BYTES))
        .clone()
}

fn logo_en_handle() -> image::Handle {
    static HANDLE: OnceLock<image::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| image::Handle::from_bytes(LOGO_EN_BYTES))
        .clone()
}

pub fn brand_logo_handle(locale_code: &str) -> image::Handle {
    if use_pt_logo(locale_code) {
        logo_pt_handle()
    } else {
        logo_en_handle()
    }
}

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
    let logo_handle = brand_logo_handle(i18n.active_code());

    let brand = container(
        image(logo_handle)
            .width(Length::Fixed(150.0))
            .height(Length::Fixed(46.0))
            .content_fit(ContentFit::Contain),
    )
    .padding([2, 6])
    .style(theme::brand_logo_container_style);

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

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

    #[test]
    fn header_logos_are_valid_pngs_and_select_by_locale() {
        assert!(LOGO_PT_BYTES.starts_with(PNG_SIGNATURE));
        assert!(LOGO_EN_BYTES.starts_with(PNG_SIGNATURE));
        assert_ne!(LOGO_PT_BYTES, LOGO_EN_BYTES);

        assert!(use_pt_logo("pt-BR"));
        assert!(use_pt_logo("pt"));
        assert!(use_pt_logo("PT-PT"));
        assert!(!use_pt_logo("en"));
        assert!(!use_pt_logo("es"));
    }
}
