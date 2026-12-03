use iced::widget::{
    button, column, container, pick_list, row, rule, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Length};
use yt_core::{I18n, VideoFilter};

use crate::app::{new_channel_input_id, new_folder_input_id};
use crate::message::Message;
use crate::state::{truncate_text, ChannelListItem, FolderOption, FolderTreeItem};
use crate::theme::{self, SIDEBAR_WIDTH, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META};

pub struct SidebarProps<'a> {
    pub i18n: &'a I18n,
    pub active_filter: VideoFilter,
    pub active_channel: Option<&'a str>,
    pub total_videos: usize,
    pub favorites_count: usize,
    pub unfiled_count: usize,
    pub folder_tree: Vec<FolderTreeItem>,
    pub channel_list: Vec<ChannelListItem>,
    pub parent_folder_options: Vec<FolderOption>,
    pub show_new_folder_form: bool,
    pub new_folder_parent_id: Option<i64>,
    pub new_folder_name: &'a str,
    pub show_new_channel_form: bool,
    pub new_channel_name: &'a str,
    pub db_connected: bool,
}

pub fn view<'a>(props: SidebarProps<'a>) -> Element<'a, Message> {
    let i18n = props.i18n;
    let filters_header = text(i18n.t("sidebar.library"))
        .size(11.0)
        .color(theme::TEXT_SECONDARY);
    let no_channel = props.active_channel.is_none();

    let filter_all = nav_filter_row(
        "▣",
        i18n.t("sidebar.all_videos"),
        props.total_videos,
        no_channel && props.active_filter == VideoFilter::All,
        false,
        Message::SelectFilter(VideoFilter::All),
    );
    let filter_favorites = nav_filter_row(
        "★",
        i18n.t("sidebar.favorites"),
        props.favorites_count,
        no_channel && props.active_filter == VideoFilter::Favorites,
        true,
        Message::SelectFilter(VideoFilter::Favorites),
    );
    let filter_unfiled = nav_filter_row(
        "◫",
        i18n.t("sidebar.unfiled"),
        props.unfiled_count,
        no_channel && props.active_filter == VideoFilter::Unfiled,
        false,
        Message::SelectFilter(VideoFilter::Unfiled),
    );

    let catalog_header = row![
        text(i18n.t("sidebar.catalog"))
            .size(11.0)
            .color(theme::TEXT_SECONDARY),
        space::horizontal(),
        button(text(i18n.t("sidebar.new")).size(TEXT_META))
            .on_press(Message::ToggleNewFolderForm { parent_id: None })
            .padding([3, 8])
            .style(theme::secondary_button_style),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut catalog_section = column![catalog_header].spacing(SPACE_SM);

    if props.show_new_folder_form {
        let selected_parent = props
            .parent_folder_options
            .iter()
            .find(|option| option.id == props.new_folder_parent_id)
            .cloned()
            .unwrap_or_else(FolderOption::root_parent);

        let form = container(
            column![
                text("Catálogo pai:")
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
                pick_list(
                    props.parent_folder_options,
                    Some(selected_parent),
                    Message::SelectNewFolderParent
                )
                .text_size(TEXT_META)
                .padding([5, 8])
                .width(Length::Fill)
                .style(theme::folder_pick_list_style),
                text_input("Nome do catálogo...", props.new_folder_name)
                    .id(new_folder_input_id())
                    .on_input(Message::NewFolderNameChanged)
                    .on_submit(Message::SubmitNewFolder)
                    .padding([6, 8])
                    .size(TEXT_META)
                    .style(theme::search_input_style),
                row![
                    button(text("Criar").size(TEXT_META))
                        .on_press_maybe(
                            (!props.new_folder_name.trim().is_empty())
                                .then_some(Message::SubmitNewFolder)
                        )
                        .padding([4, 10])
                        .style(theme::primary_button_style),
                    button(text("Cancelar").size(TEXT_META))
                        .on_press(Message::CancelNewFolder)
                        .padding([4, 8])
                        .style(theme::secondary_button_style),
                ]
                .spacing(SPACE_XS),
            ]
            .spacing(SPACE_SM),
        )
        .padding(SPACE_SM)
        .width(Length::Fill)
        .style(theme::inset_panel_style);

        catalog_section = catalog_section.push(form);
    }

    let mut tree_column = column![].spacing(SPACE_XS);
    if props.folder_tree.is_empty() {
        tree_column = tree_column.push(
            container(
                text("Nenhum catálogo criado.\nClique em + Novo.")
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::inset_panel_style),
        );
    } else {
        for item in &props.folder_tree {
            let is_active =
                no_channel && props.active_filter == VideoFilter::Folder(item.folder.id);
            tree_column = tree_column.push(folder_row(item, is_active));
        }
    }

    let catalog_scroll = scrollable(tree_column)
        .height(Length::FillPortion(3))
        .style(theme::subtle_scrollable_style);

    // Subscribed Channels section
    let channels_header = row![
        text("CANAIS INSCRITOS")
            .size(11.0)
            .color(theme::TEXT_SECONDARY),
        space::horizontal(),
        button(text("+ Canal").size(TEXT_META))
            .on_press(Message::ToggleNewChannelForm)
            .padding([3, 8])
            .style(theme::secondary_button_style),
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut channels_section = column![channels_header].spacing(SPACE_SM);

    if props.show_new_channel_form {
        let form = container(
            column![
                text_input("Nome do canal...", props.new_channel_name)
                    .id(new_channel_input_id())
                    .on_input(Message::NewChannelNameChanged)
                    .on_submit(Message::SubmitNewChannel)
                    .padding([6, 8])
                    .size(TEXT_META)
                    .style(theme::search_input_style),
                row![
                    button(text("Inscrever").size(TEXT_META))
                        .on_press_maybe(
                            (!props.new_channel_name.trim().is_empty())
                                .then_some(Message::SubmitNewChannel)
                        )
                        .padding([4, 10])
                        .style(theme::primary_button_style),
                    button(text("Cancelar").size(TEXT_META))
                        .on_press(Message::CancelNewChannel)
                        .padding([4, 8])
                        .style(theme::secondary_button_style),
                ]
                .spacing(SPACE_XS),
            ]
            .spacing(SPACE_SM),
        )
        .padding(SPACE_SM)
        .width(Length::Fill)
        .style(theme::inset_panel_style);

        channels_section = channels_section.push(form);
    }

    let mut channel_rows = column![].spacing(SPACE_XS);
    if props.channel_list.is_empty() {
        channel_rows = channel_rows.push(
            container(
                text("Nenhum canal inscrito.\nClique em + Canal ou inscreva-se no player.")
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::inset_panel_style),
        );
    } else {
        for item in &props.channel_list {
            let is_active = props
                .active_channel
                .is_some_and(|ch| ch.eq_ignore_ascii_case(&item.channel.name));
            channel_rows = channel_rows.push(channel_row(item, is_active));
        }
    }

    let channels_scroll = scrollable(channel_rows)
        .height(Length::FillPortion(2))
        .style(theme::subtle_scrollable_style);

    let health_card = container(
        column![
            row![
                text("ARMAZENAMENTO")
                    .size(10.0)
                    .color(theme::TEXT_SECONDARY),
                space::horizontal(),
                text(if props.db_connected {
                    "SQLITE OK"
                } else {
                    "INICIANDO"
                })
                .size(10.0)
                .color(if props.db_connected {
                    theme::STATUS_OK
                } else {
                    theme::FAVORITE_AMBER
                }),
            ]
            .align_y(Alignment::Center),
            row![
                metric_block("Catálogos", props.folder_tree.len()),
                metric_block("Canais", props.channel_list.len()),
                metric_block("Favoritos", props.favorites_count),
            ]
            .spacing(SPACE_SM)
            .width(Length::Fill),
        ]
        .spacing(SPACE_SM),
    )
    .padding(SPACE_SM)
    .width(Length::Fill)
    .style(theme::inset_panel_style);

    let content = column![
        filters_header,
        column![filter_all, filter_favorites, filter_unfiled].spacing(SPACE_XS),
        rule::horizontal(1).style(theme::subtle_rule_style),
        catalog_section,
        catalog_scroll,
        rule::horizontal(1).style(theme::subtle_rule_style),
        channels_section,
        channels_scroll,
        health_card,
    ]
    .spacing(SPACE_SM)
    .height(Length::Fill)
    .width(Length::Fill);

    container(content)
        .padding(SPACE_MD)
        .width(Length::Fixed(SIDEBAR_WIDTH))
        .height(Length::Fill)
        .style(theme::sidebar_style)
        .into()
}

fn nav_filter_row<'a>(
    icon: &'a str,
    label: &'a str,
    count: usize,
    active: bool,
    amber_icon: bool,
    message: Message,
) -> Element<'a, Message> {
    let icon_color = if amber_icon {
        theme::FAVORITE_AMBER
    } else if active {
        theme::ACCENT_RED
    } else {
        theme::TEXT_SECONDARY
    };

    let count_pill = container(text(count.to_string()).size(11.0).color(if active {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    }))
    .padding([2, 6])
    .style(if active {
        theme::pill_accent_style
    } else {
        theme::pill_neutral_style
    });

    button(
        row![
            text(icon)
                .size(TEXT_META)
                .color(icon_color)
                .shaping(text::Shaping::Advanced),
            text(label).size(TEXT_BODY).color(if active {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            }),
            space::horizontal(),
            count_pill,
        ]
        .spacing(SPACE_SM)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(message)
    .padding([8, 10])
    .width(Length::Fill)
    .style(theme::nav_item_style(active))
    .into()
}

fn folder_row<'a>(item: &FolderTreeItem, active: bool) -> Element<'a, Message> {
    let indent = (item.depth as f32) * 12.0;
    let max_chars = 13usize.saturating_sub(item.depth * 2).max(7);
    let label = truncate_text(&item.folder.name, max_chars);
    let folder_id = item.folder.id;

    let prefix = if item.depth > 0 { "↳" } else { "▸" };

    let select_btn = button(
        row![
            space::horizontal().width(Length::Fixed(indent)),
            text(prefix)
                .size(TEXT_META)
                .color(if active {
                    theme::ACCENT_RED
                } else {
                    theme::TEXT_SECONDARY
                })
                .shaping(text::Shaping::Advanced),
            text(label).size(TEXT_META).color(if active {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            }),
            space::horizontal(),
            container(
                text(item.video_count.to_string())
                    .size(11.0)
                    .color(if active {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    })
            )
            .padding([1, 5])
            .style(if active {
                theme::pill_accent_style
            } else {
                theme::pill_neutral_style
            }),
        ]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(Message::SelectFilter(VideoFilter::Folder(folder_id)))
    .padding([6, 6])
    .width(Length::Fill)
    .style(theme::nav_item_style(active));

    let add_subfolder_btn = button(text("+").size(TEXT_META).shaping(text::Shaping::Advanced))
        .on_press(Message::ToggleNewFolderForm {
            parent_id: Some(folder_id),
        })
        .padding([6, 6])
        .style(theme::icon_button_style);

    let delete_btn = button(text("×").size(TEXT_META).shaping(text::Shaping::Advanced))
        .on_press(Message::DeleteFolder(folder_id))
        .padding([6, 6])
        .style(theme::danger_icon_button_style);

    row![select_btn, add_subfolder_btn, delete_btn]
        .spacing(2)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn channel_row<'a>(item: &ChannelListItem, active: bool) -> Element<'a, Message> {
    let label = truncate_text(&item.channel.name, 16);
    let channel_id = item.channel.id;
    let next_filter = if active {
        None
    } else {
        Some(item.channel.name.clone())
    };

    let select_btn = button(
        row![
            text("◎")
                .size(11.0)
                .color(if active {
                    theme::ACCENT_RED
                } else {
                    theme::TEXT_SECONDARY
                })
                .shaping(text::Shaping::Advanced),
            text(label).size(TEXT_META).color(if active {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            }),
            space::horizontal(),
            container(
                text(item.video_count.to_string())
                    .size(11.0)
                    .color(if active {
                        theme::TEXT_PRIMARY
                    } else {
                        theme::TEXT_SECONDARY
                    })
            )
            .padding([1, 5])
            .style(if active {
                theme::pill_accent_style
            } else {
                theme::pill_neutral_style
            }),
        ]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(Message::SelectChannelFilter(next_filter))
    .padding([6, 6])
    .width(Length::Fill)
    .style(theme::nav_item_style(active));

    let remove_btn = button(text("×").size(TEXT_META).shaping(text::Shaping::Advanced))
        .on_press(Message::UnsubscribeChannel(channel_id))
        .padding([6, 6])
        .style(theme::danger_icon_button_style);

    row![select_btn, remove_btn]
        .spacing(2)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn metric_block<'a>(label: &'a str, value: usize) -> Element<'a, Message> {
    column![
        text(label).size(10.0).color(theme::TEXT_SECONDARY),
        text(value.to_string())
            .size(TEXT_BODY)
            .color(theme::TEXT_PRIMARY),
    ]
    .spacing(2)
    .width(Length::Fill)
    .into()
}
