use std::path::Path;

use iced::widget::{
    button, column, container, image, row, slider, space, text, text_editor, text_input,
};
use iced::{Alignment, ContentFit, Element, Length};
use yt_core::Video;

use crate::app::tag_editor_input_id;
use crate::message::Message;
use crate::player::format_timestamp;
use crate::theme::{
    self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE,
};

const NOTES_PANEL_WIDTH: f32 = 320.0;

pub struct PlayerViewProps<'a> {
    pub video: &'a Video,
    pub catalog_name: &'a str,
    pub is_channel_subscribed: bool,
    pub frame: Option<&'a image::Handle>,
    pub is_loading: bool,
    pub is_playing: bool,
    pub is_muted: bool,
    pub is_fullscreen: bool,
    pub show_notes_panel: bool,
    pub notes_content: &'a text_editor::Content,
    pub notes_dirty: bool,
    pub volume: f64,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub error: Option<&'a str>,
    pub editing_tags: bool,
    pub tag_input: &'a str,
}

pub fn view<'a>(props: PlayerViewProps<'a>) -> Element<'a, Message> {
    let video = props.video;

    let viewport_content: Element<'a, Message> = if let Some(err) = props.error {
        column![
            text("Não foi possível reproduzir o vídeo")
                .size(TEXT_TITLE)
                .color(theme::ACCENT_RED),
            text(err).size(TEXT_META).color(theme::TEXT_SECONDARY),
            row![
                button(text("Tentar novamente").size(TEXT_BODY))
                    .on_press(Message::PlayVideo(video.id.clone()))
                    .padding([8, 14])
                    .style(theme::primary_button_style),
                button(text("Copiar Link").size(TEXT_BODY))
                    .on_press(Message::CopyVideoUrl(video.url.clone()))
                    .padding([8, 14])
                    .style(theme::secondary_button_style),
            ]
            .spacing(SPACE_SM),
        ]
        .spacing(SPACE_MD)
        .align_x(Alignment::Center)
        .into()
    } else if let Some(handle) = props.frame {
        image(handle.clone())
            .content_fit(ContentFit::Contain)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        let mut loading_col = column![].spacing(SPACE_MD).align_x(Alignment::Center);
        if let Some(path) = video.local_thumb_path.as_deref() {
            if Path::new(path).is_file() {
                loading_col = loading_col.push(
                    image(image::Handle::from_path(path))
                        .content_fit(ContentFit::Contain)
                        .width(Length::Fixed(320.0))
                        .height(Length::Fixed(180.0)),
                );
            }
        }
        loading_col
            .push(
                text(if props.is_loading {
                    "Resolvendo stream via yt-dlp e iniciando GStreamer..."
                } else {
                    "Aguardando primeiro frame do vídeo..."
                })
                .size(TEXT_BODY)
                .color(theme::TEXT_PRIMARY),
            )
            .into()
    };

    let viewport = container(viewport_content)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::player_stage_style);

    let slider_max = if props.duration_secs > 1.0 {
        props.duration_secs
    } else {
        1.0
    };
    let slider_val = props.position_secs.clamp(0.0, slider_max);

    let controls = container(
        column![
            row![
                text(format_timestamp(props.position_secs))
                    .size(TEXT_META)
                    .color(theme::TEXT_PRIMARY),
                slider(0.0..=slider_max, slider_val, Message::PlayerSeek)
                    .step(0.5)
                    .width(Length::Fill),
                text(format_timestamp(props.duration_secs))
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(SPACE_MD)
            .align_y(Alignment::Center)
            .width(Length::Fill),
            row![
                button(
                    text(if props.is_playing {
                        "⏸ Pausar"
                    } else {
                        "▶ Reproduzir"
                    })
                    .size(TEXT_BODY)
                    .shaping(text::Shaping::Advanced),
                )
                .on_press_maybe(
                    (!props.is_loading && props.error.is_none())
                        .then_some(Message::PlayerTogglePlayPause)
                )
                .padding([8, 14])
                .style(theme::primary_button_style),
                button(text("-10s").size(TEXT_META))
                    .on_press_maybe(
                        (!props.is_loading && props.error.is_none())
                            .then_some(Message::PlayerSeekRelative(-10.0))
                    )
                    .padding([8, 10])
                    .style(theme::secondary_button_style),
                button(text("+10s").size(TEXT_META))
                    .on_press_maybe(
                        (!props.is_loading && props.error.is_none())
                            .then_some(Message::PlayerSeekRelative(10.0))
                    )
                    .padding([8, 10])
                    .style(theme::secondary_button_style),
                space::horizontal(),
                button(
                    text(if props.is_muted { "🔇" } else { "🔊" })
                        .size(TEXT_BODY)
                        .shaping(text::Shaping::Advanced),
                )
                .on_press(Message::PlayerToggleMute)
                .padding([6, 10])
                .style(theme::secondary_button_style),
                slider(0.0..=1.0, props.volume, Message::PlayerVolumeChanged)
                    .step(0.05)
                    .width(Length::Fixed(96.0)),
                text(format!("{}%", (props.volume * 100.0).round() as u8))
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY)
                    .width(Length::Fixed(36.0)),
                button(
                    text(if props.show_notes_panel {
                        "Ocultar Notas"
                    } else {
                        "Anotações"
                    })
                    .size(TEXT_META),
                )
                .on_press(Message::PlayerToggleNotesPanel)
                .padding([6, 10])
                .style(theme::tag_chip_style(props.show_notes_panel)),
                button(
                    text(if props.is_fullscreen {
                        "⤢ Sair Tela Cheia"
                    } else {
                        "⛶ Tela Cheia"
                    })
                    .size(TEXT_META)
                    .shaping(text::Shaping::Advanced),
                )
                .on_press(Message::PlayerToggleFullscreen)
                .padding([6, 10])
                .style(theme::secondary_button_style),
            ]
            .spacing(SPACE_SM)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(SPACE_SM),
    )
    .padding(SPACE_MD)
    .width(Length::Fill)
    .style(theme::card_style);

    let mut left_column = column![viewport, controls]
        .spacing(SPACE_MD)
        .width(Length::Fill)
        .height(Length::Fill);

    if !props.is_fullscreen {
        let mut tag_chips = row![text("TAGS:").size(11.0).color(theme::TEXT_SECONDARY)]
            .spacing(SPACE_XS)
            .align_y(Alignment::Center);

        for tag in &video.tags {
            tag_chips = tag_chips.push(
                row![
                    container(
                        text(format!("#{tag}"))
                            .size(11.0)
                            .color(theme::TEXT_PRIMARY)
                    )
                    .padding([3, 8])
                    .style(theme::pill_neutral_style),
                    button(text("×").size(10.0).shaping(text::Shaping::Advanced))
                        .on_press(Message::RemoveTag(video.id.clone(), tag.clone()))
                        .padding([3, 5])
                        .style(theme::danger_icon_button_style),
                ]
                .spacing(1)
                .align_y(Alignment::Center),
            );
        }

        tag_chips = tag_chips.push(
            button(text("+ tag").size(11.0))
                .on_press(Message::OpenTagEditor(video.id.clone()))
                .padding([3, 8])
                .style(theme::tag_chip_style(props.editing_tags)),
        );

        let mut meta_footer = column![tag_chips.wrap()]
            .spacing(SPACE_XS)
            .width(Length::Fill);

        if props.editing_tags {
            let video_id = video.id.clone();
            meta_footer = meta_footer.push(
                row![
                    text_input("Adicionar tags (ex: rust, aula, resumo)", props.tag_input)
                        .id(tag_editor_input_id())
                        .on_input(Message::TagInputChanged)
                        .on_submit(Message::SubmitTags(video_id.clone()))
                        .padding([6, 10])
                        .size(TEXT_META)
                        .width(Length::Fixed(300.0))
                        .style(theme::search_input_style),
                    button(text("Adicionar").size(TEXT_META))
                        .on_press_maybe(
                            (!props.tag_input.trim().is_empty())
                                .then_some(Message::SubmitTags(video_id))
                        )
                        .padding([6, 12])
                        .style(theme::primary_button_style),
                    button(text("Cancelar").size(TEXT_META))
                        .on_press(Message::CancelTagEditor)
                        .padding([6, 10])
                        .style(theme::secondary_button_style),
                ]
                .spacing(SPACE_XS)
                .align_y(Alignment::Center),
            );
        }

        left_column = left_column.push(meta_footer);
    }

    let mut stage_row = row![left_column]
        .spacing(SPACE_MD)
        .width(Length::Fill)
        .height(Length::Fill);

    if props.show_notes_panel {
        let notes_panel = notes_column(props.notes_content, props.notes_dirty, props.position_secs);
        stage_row = stage_row.push(notes_panel);
    }

    if props.is_fullscreen {
        return container(stage_row)
            .padding(SPACE_SM)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root_style)
            .into();
    }

    let back_btn = button(
        text("← Voltar")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ClosePlayer)
    .padding([6, 12])
    .style(theme::secondary_button_style);

    let subscribe_btn = button(
        text(if props.is_channel_subscribed {
            "✓ Inscrito"
        } else {
            "+ Inscrever"
        })
        .size(11.0)
        .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ToggleSubscribeChannel(video.channel_title.clone()))
    .padding([3, 8])
    .style(theme::tag_chip_style(props.is_channel_subscribed));

    let catalog_pill = container(
        text(props.catalog_name)
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
    )
    .padding([4, 10])
    .style(theme::pill_neutral_style);

    let fav_btn = button(
        text(if video.is_favorite {
            "★ Favorito"
        } else {
            "☆ Favoritar"
        })
        .size(TEXT_META)
        .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ToggleFavorite(video.id.clone()))
    .padding([6, 10])
    .style(theme::favorite_button_style(video.is_favorite));

    let open_browser_btn = button(
        text("↗ Navegador")
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::OpenInBrowser(video.url.clone()))
    .padding([6, 10])
    .style(theme::secondary_button_style);

    let copy_btn = button(text("Copiar Link").size(TEXT_META))
        .on_press(Message::CopyVideoUrl(video.url.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

    let header_bar = row![
        back_btn,
        column![
            text(&video.title)
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            row![
                text(&video.channel_title)
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),
                subscribe_btn,
            ]
            .spacing(SPACE_SM)
            .align_y(Alignment::Center),
        ]
        .spacing(2)
        .width(Length::Fill),
        catalog_pill,
        fav_btn,
        open_browser_btn,
        copy_btn,
    ]
    .spacing(SPACE_MD)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(
        column![header_bar, stage_row]
            .spacing(SPACE_MD)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .padding(SPACE_LG)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::app_root_style)
    .into()
}

fn notes_column<'a>(
    notes_content: &'a text_editor::Content,
    notes_dirty: bool,
    position_secs: f64,
) -> Element<'a, Message> {
    let status_pill = container(
        text(if notes_dirty { "Não salvo" } else { "Salvo" })
            .size(10.0)
            .color(if notes_dirty {
                theme::FAVORITE_AMBER
            } else {
                theme::STATUS_OK
            }),
    )
    .padding([2, 8])
    .style(if notes_dirty {
        theme::pill_favorite_style
    } else {
        theme::pill_ok_style
    });

    let header = row![
        text("ANOTAÇÕES").size(11.0).color(theme::TEXT_SECONDARY),
        space::horizontal(),
        status_pill,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let stamp_label = format!("+ Carimbo [{}]", format_timestamp(position_secs));
    let timestamp_btn = button(text(stamp_label).size(TEXT_META))
        .on_press(Message::InsertTimestampNote)
        .padding([5, 10])
        .width(Length::Fill)
        .style(theme::secondary_button_style);

    let editor = text_editor(notes_content)
        .placeholder("Escreva suas anotações, resumos ou timestamps deste vídeo...")
        .on_action(Message::PlayerNotesAction)
        .padding(SPACE_SM)
        .size(TEXT_BODY)
        .height(Length::Fill)
        .style(theme::notes_editor_style);

    let save_btn = button(text("Salvar Anotações").size(TEXT_BODY))
        .on_press_maybe(notes_dirty.then_some(Message::SaveVideoNotes))
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::primary_button_style);

    container(
        column![header, timestamp_btn, editor, save_btn]
            .spacing(SPACE_SM)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .padding(SPACE_MD)
    .width(Length::Fixed(NOTES_PANEL_WIDTH))
    .height(Length::Fill)
    .style(theme::card_style)
    .into()
}
