use std::path::Path;

use iced::widget::{
    button, column, container, image, mouse_area, pick_list, row, space, stack, text, text_input,
};
use iced::{Alignment, ContentFit, Element, Length};
use yt_core::{decode_html_entities, I18n, Video};

use crate::app::tag_editor_input_id;
use crate::message::Message;
use crate::state::{truncate_text, FolderOption};
use crate::theme::{self, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META};

const CARD_THUMB_HEIGHT: f32 = 164.0;
const LIST_THUMB_WIDTH: f32 = 144.0;
const LIST_THUMB_HEIGHT: f32 = 81.0;

pub struct VideoCardProps<'a, 'b> {
    pub i18n: &'a I18n,
    pub video: &'a Video,
    pub folder_options: &'b [FolderOption],
    pub active_tag: Option<&'a str>,
    pub editing_tags: bool,
    pub tag_input: &'a str,
    pub selection_mode: bool,
    pub is_selected: bool,
}

pub fn card_view<'a>(props: VideoCardProps<'a, '_>) -> Element<'a, Message> {
    let i18n = props.i18n;
    let video = props.video;
    let selected_folder = props
        .folder_options
        .iter()
        .find(|option| option.id == video.folder_id)
        .cloned()
        .unwrap_or_else(FolderOption::unfiled);

    let thumb_element = thumbnail_box(
        video,
        Length::Fill,
        Length::Fixed(CARD_THUMB_HEIGHT),
        props.selection_mode,
    );

    let decoded_channel = decode_html_entities(&video.channel_title);
    let decoded_title = decode_html_entities(&video.title);

    let channel_line = row![
        text(truncate_text(&decoded_channel, 26))
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        space::horizontal(),
        text(if video.is_favorite {
            i18n.t("card.favorite_label")
        } else {
            ""
        })
        .size(11.0)
        .color(theme::FAVORITE_AMBER)
        .shaping(text::Shaping::Advanced),
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let title = text(truncate_text(&decoded_title, 76))
        .size(TEXT_BODY)
        .color(theme::TEXT_PRIMARY)
        .height(Length::Fixed(40.0));

    let mut body = column![].spacing(SPACE_SM);

    if props.selection_mode {
        let select_btn = button(
            text(if props.is_selected {
                i18n.t("card.selected")
            } else {
                i18n.t("card.select")
            })
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
        )
        .on_press(Message::ToggleVideoSelection(video.id.clone()))
        .padding([4, 10])
        .width(Length::Fill)
        .style(if props.is_selected {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        });
        body = body.push(select_btn);
    }

    body = body.push(thumb_element).push(channel_line).push(title);

    if let Some(notes) = video
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|notes| !notes.is_empty())
    {
        let notes_box = container(
            text(truncate_text(notes, 72))
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        )
        .padding([6, 8])
        .width(Length::Fill)
        .style(theme::inset_panel_style);

        body = body.push(notes_box);
    }

    body = body.push(tags_section(
        video,
        props.active_tag,
        props.editing_tags,
        props.tag_input,
    ));

    let video_id_for_move = video.id.clone();
    let folder_picker = pick_list(
        props.folder_options.to_vec(),
        Some(selected_folder),
        move |option| Message::MoveVideoToFolder(video_id_for_move.clone(), option),
    )
    .text_size(TEXT_META)
    .padding([5, 8])
    .width(Length::Fill)
    .style(theme::folder_pick_list_style);

    let play_btn = button(
        text("▶ Assistir")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::PlayVideo(video.id.clone()))
    .padding([5, 10])
    .style(theme::primary_button_style);

    let fav_btn = button(
        text(if video.is_favorite { "★" } else { "☆" })
            .size(TEXT_BODY)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ToggleFavorite(video.id.clone()))
    .padding([5, 8])
    .style(theme::favorite_button_style(video.is_favorite));

    let notes_btn = button(text("Notas").size(TEXT_META))
        .on_press(Message::OpenNotesModal(video.id.clone()))
        .padding([5, 7])
        .style(theme::secondary_button_style);

    let download_btn = button(text("↓").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::OpenDownloadModal(video.id.clone()))
        .padding([5, 8])
        .style(theme::secondary_button_style);

    let open_btn = button(text("↗").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::OpenInBrowser(video.url.clone()))
        .padding([5, 8])
        .style(theme::secondary_button_style);

    let delete_btn = button(text("×").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::DeleteVideo(video.id.clone()))
        .padding([5, 8])
        .style(theme::danger_icon_button_style);

    let primary_row = row![play_btn, folder_picker]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let secondary_row = row![
        fav_btn,
        notes_btn,
        download_btn,
        open_btn,
        space::horizontal(),
        delete_btn,
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let footer = column![primary_row, secondary_row]
        .spacing(SPACE_XS)
        .width(Length::Fill);

    body = body.push(footer);

    container(body)
        .padding(SPACE_MD)
        .width(Length::Fill)
        .style(if props.is_selected {
            theme::selected_card_style
        } else {
            theme::card_style
        })
        .into()
}

pub fn list_row_view<'a>(props: VideoCardProps<'a, '_>) -> Element<'a, Message> {
    let video = props.video;
    let selected_folder = props
        .folder_options
        .iter()
        .find(|option| option.id == video.folder_id)
        .cloned()
        .unwrap_or_else(FolderOption::unfiled);

    let thumb = thumbnail_box(
        video,
        Length::Fixed(LIST_THUMB_WIDTH),
        Length::Fixed(LIST_THUMB_HEIGHT),
        props.selection_mode,
    );

    let decoded_title = decode_html_entities(&video.title);
    let decoded_channel = decode_html_entities(&video.channel_title);

    let info = column![
        text(truncate_text(&decoded_title, 88))
            .size(TEXT_BODY)
            .color(theme::TEXT_PRIMARY),
        row![
            text(truncate_text(&decoded_channel, 32))
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            text(
                video
                    .duration
                    .as_deref()
                    .map(|duration| format!("• {duration}"))
                    .unwrap_or_default()
            )
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        ]
        .spacing(SPACE_SM),
        tags_section(video, props.active_tag, props.editing_tags, props.tag_input),
    ]
    .spacing(SPACE_XS)
    .width(Length::Fill);

    let video_id_for_move = video.id.clone();
    let folder_picker = pick_list(
        props.folder_options.to_vec(),
        Some(selected_folder),
        move |option| Message::MoveVideoToFolder(video_id_for_move.clone(), option),
    )
    .text_size(TEXT_META)
    .padding([5, 8])
    .width(Length::Fixed(140.0))
    .style(theme::folder_pick_list_style);

    let play_btn = button(
        text("▶ Assistir")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::PlayVideo(video.id.clone()))
    .padding([6, 12])
    .style(theme::primary_button_style);

    let fav_btn = button(
        text(if video.is_favorite { "★" } else { "☆" })
            .size(TEXT_BODY)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ToggleFavorite(video.id.clone()))
    .padding([6, 10])
    .style(theme::favorite_button_style(video.is_favorite));

    let notes_btn = button(text("Notas").size(TEXT_META))
        .on_press(Message::OpenNotesModal(video.id.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

    let download_btn = button(
        text("↓ Baixar")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::OpenDownloadModal(video.id.clone()))
    .padding([6, 10])
    .style(theme::secondary_button_style);

    let open_btn = button(text("↗").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::OpenInBrowser(video.url.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

    let copy_btn = button(text("Copiar").size(TEXT_META))
        .on_press(Message::CopyVideoUrl(video.url.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

    let delete_btn = button(text("×").size(TEXT_BODY).shaping(text::Shaping::Advanced))
        .on_press(Message::DeleteVideo(video.id.clone()))
        .padding([6, 10])
        .style(theme::danger_icon_button_style);

    let mut row_items = row![]
        .spacing(SPACE_SM)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if props.selection_mode {
        let check_btn = button(
            text(if props.is_selected { "☑" } else { "☐" })
                .size(TEXT_BODY)
                .shaping(text::Shaping::Advanced),
        )
        .on_press(Message::ToggleVideoSelection(video.id.clone()))
        .padding([6, 10])
        .style(if props.is_selected {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        });
        row_items = row_items.push(check_btn);
    }

    container(
        row_items
            .push(thumb)
            .push(info)
            .push(play_btn)
            .push(folder_picker)
            .push(fav_btn)
            .push(notes_btn)
            .push(download_btn)
            .push(open_btn)
            .push(copy_btn)
            .push(delete_btn),
    )
    .padding(SPACE_SM)
    .width(Length::Fill)
    .style(if props.is_selected {
        theme::selected_card_style
    } else {
        theme::card_style
    })
    .into()
}

fn tags_section<'a>(
    video: &'a Video,
    active_tag: Option<&'a str>,
    editing_tags: bool,
    tag_input: &'a str,
) -> Element<'a, Message> {
    let mut chips = row![].spacing(SPACE_XS).align_y(Alignment::Center);

    for tag in &video.tags {
        let is_selected = active_tag == Some(tag.as_str());
        let filter_msg = if is_selected {
            Message::SelectTagFilter(None)
        } else {
            Message::SelectTagFilter(Some(tag.clone()))
        };

        let tag_pill = row![
            button(text(format!("#{tag}")).size(11.0))
                .on_press(filter_msg)
                .padding([2, 6])
                .style(theme::tag_chip_style(is_selected)),
            button(text("×").size(10.0).shaping(text::Shaping::Advanced))
                .on_press(Message::RemoveTag(video.id.clone(), tag.clone()))
                .padding([2, 4])
                .style(theme::danger_icon_button_style),
        ]
        .spacing(1)
        .align_y(Alignment::Center);

        chips = chips.push(tag_pill);
    }

    chips = chips.push(
        button(text("+ tag").size(11.0))
            .on_press(Message::OpenTagEditor(video.id.clone()))
            .padding([2, 6])
            .style(theme::tag_chip_style(editing_tags)),
    );

    let mut section = column![chips.wrap()].spacing(SPACE_XS).width(Length::Fill);

    if editing_tags {
        let video_id = video.id.clone();
        let editor = row![
            text_input("ex: rust, iced, design", tag_input)
                .id(tag_editor_input_id())
                .on_input(Message::TagInputChanged)
                .on_submit(Message::SubmitTags(video_id.clone()))
                .padding([4, 8])
                .size(11.0)
                .width(Length::Fill)
                .style(theme::search_input_style),
            button(text("OK").size(11.0))
                .on_press_maybe(
                    (!tag_input.trim().is_empty()).then_some(Message::SubmitTags(video_id))
                )
                .padding([4, 8])
                .style(theme::primary_button_style),
            button(text("×").size(11.0).shaping(text::Shaping::Advanced))
                .on_press(Message::CancelTagEditor)
                .padding([4, 6])
                .style(theme::icon_button_style),
        ]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        section = section.push(editor);
    }

    section.into()
}

fn thumbnail_box<'a>(
    video: &'a Video,
    width: Length,
    height: Length,
    selection_mode: bool,
) -> Element<'a, Message> {
    let base: Element<'a, Message> = match video.local_thumb_path.as_deref() {
        Some(path) if Path::new(path).is_file() => container(
            image(image::Handle::from_path(path))
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(width)
        .height(height)
        .clip(true)
        .style(theme::thumbnail_placeholder_style)
        .into(),
        _ => container(
            column![
                text("▶")
                    .size(22.0)
                    .color(theme::ACCENT_RED)
                    .shaping(text::Shaping::Advanced),
                text(format!("#{}", video.id))
                    .size(11.0)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(SPACE_XS)
            .align_x(Alignment::Center),
        )
        .center_x(width)
        .center_y(height)
        .style(theme::thumbnail_placeholder_style)
        .into(),
    };

    let thumb_element: Element<'a, Message> = if let Some(duration) = video
        .duration
        .as_deref()
        .map(str::trim)
        .filter(|duration| !duration.is_empty())
    {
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

        stack![base, badge].width(width).height(height).into()
    } else {
        base
    };

    mouse_area(thumb_element)
        .on_press(if selection_mode {
            Message::ToggleVideoSelection(video.id.clone())
        } else {
            Message::PlayVideo(video.id.clone())
        })
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}
