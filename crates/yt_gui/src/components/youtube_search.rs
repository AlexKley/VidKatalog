use std::collections::HashSet;
use std::path::Path;

use iced::widget::{
    button, column, container, image, pick_list, row, scrollable, space, stack, text,
};
use iced::{Alignment, ContentFit, Element, Length};

use crate::message::Message;
use crate::state::{
    truncate_text, FolderOption, SearchLanguage, SearchMode, StatusBanner, YouTubeSearchItem,
};
use crate::theme::{
    self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE,
};

const GRID_COLUMNS: usize = 3;
const RESULT_THUMB_HEIGHT: f32 = 160.0;

pub struct YouTubeSearchProps<'a> {
    pub query: &'a str,
    pub max_results: u8,
    pub selected_language: SearchLanguage,
    pub has_api_key: bool,
    pub is_searching: bool,
    pub is_saving_all: bool,
    pub results: &'a [YouTubeSearchItem],
    pub saved_video_ids: HashSet<&'a str>,
    pub saving_video_ids: &'a HashSet<String>,
    pub folder_options: Vec<FolderOption>,
    pub selected_save_catalog: FolderOption,
    pub banner: Option<&'a StatusBanner>,
}

pub fn view<'a>(props: YouTubeSearchProps<'a>) -> Element<'a, Message> {
    let back_btn = button(
        text("← Voltar para Biblioteca")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::SetSearchMode(SearchMode::Local))
    .padding([6, 12])
    .style(theme::secondary_button_style);

    let unsaved_count = props
        .results
        .iter()
        .filter(|item| !props.saved_video_ids.contains(item.metadata.id.as_str()))
        .count();

    let language_picker = row![
        text("Idioma:").size(TEXT_META).color(theme::TEXT_SECONDARY),
        pick_list(
            &SearchLanguage::ALL[..],
            Some(props.selected_language),
            Message::SelectSearchLanguage,
        )
        .text_size(TEXT_META)
        .padding([6, 10])
        .width(Length::Fixed(155.0))
        .style(theme::folder_pick_list_style),
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center);

    let target_catalog_label = props.selected_save_catalog.label.clone();

    let target_picker = row![
        text("Catálogo de destino:")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        pick_list(
            props.folder_options,
            Some(props.selected_save_catalog),
            Message::SelectYouTubeSaveCatalog
        )
        .text_size(TEXT_META)
        .padding([6, 10])
        .width(Length::Fixed(180.0))
        .style(theme::folder_pick_list_style),
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center);

    let save_all_label = if props.is_saving_all {
        "Salvando busca...".to_string()
    } else if unsaved_count == 0 && !props.results.is_empty() {
        "✓ Todos salvos".to_string()
    } else {
        format!("+ Salvar Busca ({unsaved_count}) no Catálogo")
    };

    let save_all_btn = button(
        text(save_all_label)
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press_maybe(
        (!props.is_saving_all && unsaved_count > 0).then_some(Message::SaveAllYouTubeResults),
    )
    .padding([7, 12])
    .style(theme::primary_button_style);

    let count_pill = container(
        text(format!(
            "{} / {} máx.",
            props.results.len(),
            props.max_results
        ))
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
    )
    .padding([4, 10])
    .style(theme::pill_neutral_style);

    let header = column![
        text(format!(
            "Busca Integrada / YouTube Data API v3 • Limite de {} vídeos por busca (máx. da API: 50/página)",
            props.max_results
        ))
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
        row![
            back_btn,
            text("Buscar no YouTube")
                .size(TEXT_TITLE + 4.0)
                .color(theme::TEXT_PRIMARY),
            count_pill,
            space::horizontal(),
            language_picker,
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill),
        container(
            row![
                target_picker,
                space::horizontal(),
                save_all_btn,
            ]
            .spacing(SPACE_MD)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::inset_panel_style),
    ]
    .spacing(SPACE_SM)
    .width(Length::Fill);

    let body: Element<'a, Message> = if !props.has_api_key {
        status_panel(
            "YOUTUBE_API_KEY não configurada",
            "Defina YOUTUBE_API_KEY no arquivo .env na raiz do projeto para pesquisar no YouTube. Você ainda pode importar links diretos via '+ Adicionar URL' (usando fallback oEmbed).",
        )
    } else if props.is_searching {
        status_panel(
            "Buscando no YouTube...",
            "Consultando YouTube Data API v3 e baixando thumbnails para visualização rápida.",
        )
    } else if props.results.is_empty() {
        let subtitle = if props.query.trim().is_empty() {
            "Digite o tema ou canal na barra superior (modo YouTube), escolha o idioma desejado e pressione Enter."
        } else {
            "Nenhum vídeo encontrado para essa busca. Tente outros termos ou altere o filtro de idioma."
        };
        status_panel("Pesquise vídeos sem sair do BeyondYouTube", subtitle)
    } else {
        let mut rows = column![].spacing(SPACE_MD).width(Length::Fill);
        for chunk in props.results.chunks(GRID_COLUMNS) {
            let mut grid_row = row![].spacing(SPACE_MD).width(Length::Fill);
            for item in chunk {
                let is_saved = props.saved_video_ids.contains(item.metadata.id.as_str());
                let is_saving =
                    props.is_saving_all || props.saving_video_ids.contains(&item.metadata.id);
                grid_row = grid_row.push(result_card(
                    item,
                    &target_catalog_label,
                    is_saved,
                    is_saving,
                ));
            }
            for _ in chunk.len()..GRID_COLUMNS {
                grid_row = grid_row.push(space::horizontal().width(Length::Fill));
            }
            rows = rows.push(grid_row);
        }
        rows.into()
    };

    let scrollable_body = scrollable(container(body).width(Length::Fill).padding([0, 4]))
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable_style);

    let mut layout = column![header].spacing(SPACE_MD).height(Length::Fill);

    if let Some(banner) = props.banner {
        let banner_bar = container(
            row![
                text(&banner.message)
                    .size(TEXT_META)
                    .color(theme::TEXT_PRIMARY),
                space::horizontal(),
                button(text("×").size(TEXT_META).shaping(text::Shaping::Advanced))
                    .on_press(Message::DismissBanner)
                    .padding([2, 6])
                    .style(theme::icon_button_style),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::toast_style(banner.is_error));

        layout = layout.push(banner_bar);
    }

    layout = layout.push(scrollable_body);

    container(layout)
        .padding(SPACE_LG)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root_style)
        .into()
}

fn result_card<'a>(
    item: &'a YouTubeSearchItem,
    target_catalog_label: &str,
    is_saved: bool,
    is_saving: bool,
) -> Element<'a, Message> {
    let meta = &item.metadata;

    let thumb_base: Element<'a, Message> = match item.cached_thumb_path.as_deref() {
        Some(path) if Path::new(path).is_file() => container(
            image(image::Handle::from_path(path))
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fixed(RESULT_THUMB_HEIGHT))
        .clip(true)
        .style(theme::thumbnail_placeholder_style)
        .into(),
        _ => container(
            column![
                text("▶")
                    .size(22.0)
                    .color(theme::ACCENT_RED)
                    .shaping(text::Shaping::Advanced),
                text(format!("#{}", meta.id))
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(SPACE_XS)
            .align_x(Alignment::Center),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fixed(RESULT_THUMB_HEIGHT))
        .style(theme::thumbnail_placeholder_style)
        .into(),
    };

    let thumb: Element<'a, Message> = if let Some(duration) = meta.duration.as_deref() {
        let badge = container(
            container(text(duration).size(11.0).color(theme::TEXT_PRIMARY))
                .padding([2, 6])
                .style(theme::duration_badge_style),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(SPACE_SM)
        .align_x(Alignment::End)
        .align_y(Alignment::End);

        stack![thumb_base, badge]
            .width(Length::Fill)
            .height(Length::Fixed(RESULT_THUMB_HEIGHT))
            .into()
    } else {
        thumb_base
    };

    let primary_action: Element<'a, Message> = if is_saved {
        row![
            container(
                text("✓ Salvo")
                    .size(TEXT_META)
                    .color(theme::STATUS_OK)
                    .shaping(text::Shaping::Advanced)
            )
            .padding([5, 10])
            .style(theme::pill_ok_style),
            button(
                text("▶ Assistir")
                    .size(TEXT_META)
                    .shaping(text::Shaping::Advanced)
            )
            .on_press(Message::PlayVideo(meta.id.clone()))
            .padding([5, 10])
            .style(theme::primary_button_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::Fill)
        .into()
    } else {
        let save_label = if is_saving {
            "Salvando...".to_string()
        } else {
            format!("+ Salvar em {}", truncate_text(target_catalog_label, 14))
        };
        button(text(save_label).size(TEXT_META))
            .on_press_maybe((!is_saving).then(|| Message::SaveYouTubeResult(item.clone())))
            .padding([6, 12])
            .width(Length::Fill)
            .style(theme::primary_button_style)
            .into()
    };

    let open_browser_btn = button(text("↗").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::OpenInBrowser(meta.url.clone()))
        .padding([5, 10])
        .style(theme::secondary_button_style);

    let body = column![
        thumb,
        text(truncate_text(&meta.channel_title, 30))
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        text(truncate_text(&meta.title, 76))
            .size(TEXT_BODY)
            .color(theme::TEXT_PRIMARY)
            .height(Length::Fixed(40.0)),
        row![primary_action, open_browser_btn]
            .spacing(SPACE_XS)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    ]
    .spacing(SPACE_SM);

    container(body)
        .padding(SPACE_MD)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
}

fn status_panel<'a>(headline: &'a str, subtitle: &'a str) -> Element<'a, Message> {
    container(
        column![
            text("▶")
                .size(28.0)
                .color(theme::ACCENT_RED)
                .shaping(text::Shaping::Advanced),
            text(headline).size(TEXT_TITLE).color(theme::TEXT_PRIMARY),
            text(subtitle).size(TEXT_BODY).color(theme::TEXT_SECONDARY),
        ]
        .spacing(SPACE_SM)
        .align_x(Alignment::Center),
    )
    .padding(32)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .style(theme::inset_panel_style)
    .into()
}
