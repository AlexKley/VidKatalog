use std::collections::HashSet;

use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Length};
use yt_core::{I18n, Video, VideoFilter};

use crate::app::quick_url_input_id;
use crate::components::video_card;
use crate::message::Message;
use crate::state::{FolderOption, StatusBanner, ViewMode};
use crate::theme::{
    self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE,
};

pub struct WorkspaceProps<'a> {
    pub i18n: &'a I18n,
    pub breadcrumb: String,
    pub section_title: String,
    pub active_filter: VideoFilter,
    pub active_channel: Option<&'a str>,
    pub active_tag: Option<&'a str>,
    pub all_tags: Vec<(String, usize)>,
    pub view_mode: ViewMode,
    pub grid_columns: usize,
    pub selection_mode: bool,
    pub selected_video_ids: &'a HashSet<String>,
    pub videos: Vec<&'a Video>,
    pub folder_options: Vec<FolderOption>,
    pub editing_tags_video_id: Option<&'a str>,
    pub tag_input: &'a str,
    pub quick_url_input: &'a str,
    pub is_ingesting: bool,
    pub banner: Option<&'a StatusBanner>,
}

pub fn view<'a>(props: WorkspaceProps<'a>) -> Element<'a, Message> {
    let i18n = props.i18n;
    let mut header_actions = row![].spacing(SPACE_SM).align_y(Alignment::Center);

    if props.active_channel.is_some() {
        header_actions = header_actions.push(
            button(text(i18n.t("workspace.show_all_channels")).size(TEXT_META))
                .on_press(Message::SelectChannelFilter(None))
                .padding([6, 10])
                .style(theme::secondary_button_style),
        );
    } else if let VideoFilter::Folder(folder_id) = props.active_filter {
        header_actions = header_actions.push(
            button(text(i18n.t("workspace.new_subcatalog")).size(TEXT_META))
                .on_press(Message::ToggleNewFolderForm {
                    parent_id: Some(folder_id),
                })
                .padding([6, 10])
                .style(theme::secondary_button_style),
        );
    }

    let grid_toggle = button(text(i18n.t("workspace.grid")).size(TEXT_META))
        .on_press(Message::SetViewMode(ViewMode::Grid))
        .padding([6, 10])
        .style(if props.view_mode == ViewMode::Grid {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        });

    let list_toggle = button(text(i18n.t("workspace.list")).size(TEXT_META))
        .on_press(Message::SetViewMode(ViewMode::List))
        .padding([6, 10])
        .style(if props.view_mode == ViewMode::List {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        });

    if !props.videos.is_empty() || props.selection_mode {
        let select_toggle = button(
            text(if props.selection_mode {
                i18n.t("workspace.select_cancel")
            } else {
                i18n.t("workspace.select")
            })
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
        )
        .on_press(Message::ToggleSelectionMode)
        .padding([6, 10])
        .style(if props.selection_mode {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        });
        header_actions = header_actions.push(select_toggle);
    }

    header_actions = header_actions.push(grid_toggle).push(list_toggle);

    let count_pill = container(
        text(format!(
            "{} {}",
            props.videos.len(),
            if props.videos.len() == 1 {
                "vídeo"
            } else {
                "vídeos"
            }
        ))
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
    )
    .padding([4, 10])
    .style(
        if props.active_channel.is_none() && props.active_filter == VideoFilter::Favorites {
            theme::pill_favorite_style
        } else {
            theme::pill_neutral_style
        },
    );

    let quick_ingest_target = match (props.active_channel, props.active_filter) {
        (None, VideoFilter::Folder(_)) => format!("Salvar no catálogo \"{}\"", props.section_title),
        _ => "Salvar na biblioteca local".to_string(),
    };

    let workspace_header = column![
        text(props.breadcrumb)
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        row![
            text(props.section_title)
                .size(TEXT_TITLE + 4.0)
                .color(theme::TEXT_PRIMARY),
            count_pill,
            space::horizontal(),
            header_actions,
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    ]
    .spacing(SPACE_XS)
    .width(Length::Fill);

    let body: Element<'a, Message> = if props.videos.is_empty() {
        empty_state(props.active_filter, props.active_channel, props.active_tag)
    } else {
        match props.view_mode {
            ViewMode::Grid => grid_view(
                i18n,
                &props.videos,
                &props.folder_options,
                props.active_tag,
                props.editing_tags_video_id,
                props.tag_input,
                props.grid_columns.max(1),
                props.selection_mode,
                props.selected_video_ids,
            ),
            ViewMode::List => list_view(
                i18n,
                &props.videos,
                &props.folder_options,
                props.active_tag,
                props.editing_tags_video_id,
                props.tag_input,
                props.selection_mode,
                props.selected_video_ids,
            ),
        }
    };

    let scrollable_body = scrollable(container(body).width(Length::Fill).padding([0, 4]))
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable_style);

    let quick_ingest = container(
        row![
            column![
                text("Importação Rápida")
                    .size(TEXT_META)
                    .color(theme::TEXT_PRIMARY),
                text(quick_ingest_target)
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(2),
            text_input(
                props.i18n.t("workspace.quick_url_placeholder"),
                props.quick_url_input,
            )
            .id(quick_url_input_id())
            .on_input(Message::QuickUrlChanged)
            .on_submit(Message::SubmitQuickUrl)
            .padding([8, 12])
            .size(TEXT_BODY)
            .width(Length::Fill)
            .style(theme::search_input_style),
            button(
                text(if props.is_ingesting {
                    props.i18n.t("workspace.saving")
                } else {
                    props.i18n.t("workspace.save_quick")
                })
                .size(TEXT_BODY)
                .shaping(text::Shaping::Advanced),
            )
            .on_press_maybe(
                (!props.is_ingesting && !props.quick_url_input.trim().is_empty())
                    .then_some(Message::SubmitQuickUrl)
            )
            .padding([8, 14])
            .style(theme::primary_button_style),
        ]
        .spacing(SPACE_MD)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding(SPACE_MD)
    .width(Length::Fill)
    .style(theme::card_style);

    let mut layout = column![workspace_header]
        .spacing(SPACE_MD)
        .height(Length::Fill);

    if props.selection_mode {
        let selected_count = props.selected_video_ids.len();
        let delete_label = format!("{} ({selected_count})", i18n.t("workspace.delete_selected"));
        let bulk_bar = container(
            row![
                container(
                    text(format!("{selected_count}"))
                        .size(TEXT_META)
                        .color(theme::TEXT_PRIMARY)
                )
                .padding([3, 10])
                .style(theme::pill_accent_style),
                button(text(i18n.t("workspace.select_all")).size(TEXT_META))
                    .on_press_maybe(
                        (!props.videos.is_empty()).then_some(Message::SelectAllVisibleVideos)
                    )
                    .padding([5, 10])
                    .style(theme::secondary_button_style),
                button(text(i18n.t("workspace.clear_selection")).size(TEXT_META))
                    .on_press_maybe((selected_count > 0).then_some(Message::ClearVideoSelection))
                    .padding([5, 10])
                    .style(theme::secondary_button_style),
                space::horizontal(),
                button(text(delete_label).size(TEXT_META))
                    .on_press_maybe((selected_count > 0).then_some(Message::DeleteSelectedVideos))
                    .padding([6, 12])
                    .style(theme::primary_button_style),
            ]
            .spacing(SPACE_SM)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .padding([SPACE_SM, SPACE_MD])
        .width(Length::Fill)
        .style(theme::card_style);

        layout = layout.push(bulk_bar);
    }

    if !props.all_tags.is_empty() {
        let mut tag_row = row![text("TAGS:").size(11.0).color(theme::TEXT_SECONDARY)]
            .spacing(SPACE_XS)
            .align_y(Alignment::Center);

        for (tag, count) in &props.all_tags {
            let is_active = props.active_tag == Some(tag.as_str());
            let next = if is_active { None } else { Some(tag.clone()) };
            tag_row = tag_row.push(
                button(text(format!("#{tag} ({count})")).size(11.0))
                    .on_press(Message::SelectTagFilter(next))
                    .padding([4, 8])
                    .style(theme::tag_chip_style(is_active)),
            );
        }

        if props.active_tag.is_some() {
            tag_row = tag_row.push(
                button(text(i18n.t("workspace.clear_tag_filter")).size(11.0))
                    .on_press(Message::SelectTagFilter(None))
                    .padding([4, 8])
                    .style(theme::secondary_button_style),
            );
        }

        layout = layout.push(tag_row.wrap());
    }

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

    layout = layout.push(scrollable_body).push(quick_ingest);

    container(layout)
        .padding(SPACE_LG)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root_style)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn grid_view<'a>(
    i18n: &'a I18n,
    videos: &[&'a Video],
    folder_options: &[FolderOption],
    active_tag: Option<&'a str>,
    editing_tags_video_id: Option<&'a str>,
    tag_input: &'a str,
    grid_columns: usize,
    selection_mode: bool,
    selected_video_ids: &HashSet<String>,
) -> Element<'a, Message> {
    let cols = grid_columns.max(1);
    let mut rows = column![].spacing(SPACE_MD).width(Length::Fill);

    for chunk in videos.chunks(cols) {
        let mut grid_row = row![].spacing(SPACE_MD).width(Length::Fill);
        for video in chunk {
            grid_row = grid_row.push(video_card::card_view(video_card::VideoCardProps {
                i18n,
                video,
                folder_options,
                active_tag,
                editing_tags: editing_tags_video_id == Some(video.id.as_str()),
                tag_input,
                selection_mode,
                is_selected: selected_video_ids.contains(&video.id),
            }));
        }
        for _ in chunk.len()..cols {
            grid_row = grid_row.push(space::horizontal().width(Length::Fill));
        }
        rows = rows.push(grid_row);
    }

    rows.into()
}

#[allow(clippy::too_many_arguments)]
fn list_view<'a>(
    i18n: &'a I18n,
    videos: &[&'a Video],
    folder_options: &[FolderOption],
    active_tag: Option<&'a str>,
    editing_tags_video_id: Option<&'a str>,
    tag_input: &'a str,
    selection_mode: bool,
    selected_video_ids: &HashSet<String>,
) -> Element<'a, Message> {
    let mut list = column![].spacing(SPACE_SM).width(Length::Fill);
    for video in videos {
        list = list.push(video_card::list_row_view(video_card::VideoCardProps {
            i18n,
            video,
            folder_options,
            active_tag,
            editing_tags: editing_tags_video_id == Some(video.id.as_str()),
            tag_input,
            selection_mode,
            is_selected: selected_video_ids.contains(&video.id),
        }));
    }
    list.into()
}

fn empty_state<'a>(
    filter: VideoFilter,
    active_channel: Option<&'a str>,
    active_tag: Option<&'a str>,
) -> Element<'a, Message> {
    let (headline, subtitle) = if let Some(channel) = active_channel {
        (
            format!("Nenhum vídeo salvo do canal \"{channel}\""),
            "Importe vídeos desse canal na barra abaixo ou selecione outro canal inscrito."
                .to_string(),
        )
    } else if let Some(tag) = active_tag {
        (
            format!("Nenhum vídeo com a tag #{tag}"),
            "Limpe o filtro de tag ou adicione essa tag a outros vídeos do catálogo.".to_string(),
        )
    } else {
        match filter {
            VideoFilter::Favorites => (
                "Nenhum vídeo favorito ainda".to_string(),
                "Clique na estrela (☆) em qualquer vídeo para destacá-lo aqui.".to_string(),
            ),
            VideoFilter::Unfiled => (
                "Nenhum vídeo sem catálogo".to_string(),
                "Todos os seus vídeos já estão organizados ou a biblioteca ainda está vazia."
                    .to_string(),
            ),
            VideoFilter::Folder(_) => (
                "Este catálogo está vazio".to_string(),
                "Cole uma URL do YouTube na barra de Importação Rápida abaixo para salvar diretamente aqui."
                    .to_string(),
            ),
            VideoFilter::All => (
                "Sua biblioteca local está pronta".to_string(),
                "Crie catálogos na barra lateral e cole uma URL do YouTube abaixo para começar a organizar seus vídeos."
                    .to_string(),
            ),
        }
    };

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
