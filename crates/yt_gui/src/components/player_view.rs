use std::path::Path;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{
    button, column, container, image, pick_list, row, rule, scrollable, slider, space, stack, text,
    text_editor, text_input,
};
use iced::{Alignment, Color, ContentFit, Element, Length, Padding};
use yt_core::{decode_html_entities, ChatMessage, ChatRole, I18n, Video, VideoTranscript};

use crate::app::{chat_input_id, tag_editor_input_id};
use crate::message::Message;
use crate::player::format_timestamp;
use crate::state::{AiKeyOption, SidePanelTab, StatusBanner};
use crate::theme::{
    self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE,
};

const SIDE_PANEL_WIDTH: f32 = 380.0;

pub struct PlayerViewProps<'a> {
    pub i18n: &'a I18n,
    pub is_preview: bool,
    pub video: &'a Video,
    pub catalog_name: &'a str,
    pub is_channel_subscribed: bool,
    pub frame: Option<&'a image::Handle>,
    pub is_loading: bool,
    pub is_playing: bool,
    pub is_muted: bool,
    pub show_subtitles: bool,
    pub has_subtitle_cues: bool,
    pub active_subtitle: Option<&'a str>,
    pub is_fullscreen: bool,
    pub show_notes_panel: bool,
    pub side_panel_tab: SidePanelTab,
    pub notes_content: &'a text_editor::Content,
    pub notes_dirty: bool,
    pub transcript: Option<&'a VideoTranscript>,
    pub is_transcribing: bool,
    pub transcript_error: Option<&'a str>,
    pub ai_key_options: Vec<AiKeyOption>,
    pub selected_ai_key: Option<AiKeyOption>,
    pub chat_history: &'a [ChatMessage],
    pub chat_input: &'a str,
    pub is_chat_loading: bool,
    pub chat_error: Option<&'a str>,
    pub banner: Option<&'a StatusBanner>,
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

    let video_stage: Element<'a, Message> = if props.error.is_none() && props.show_subtitles {
        if let Some(caption) = props.active_subtitle {
            let font_size = if props.is_fullscreen { 20.0 } else { 15.0 };
            let caption_box = container(
                text(caption)
                    .size(font_size)
                    .color(Color::WHITE)
                    .align_x(Horizontal::Center),
            )
            .padding([8, 16])
            .max_width(if props.is_fullscreen { 920.0 } else { 680.0 })
            .style(theme::subtitle_overlay_style);

            let overlay = container(caption_box)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Bottom)
                .padding(Padding {
                    top: 0.0,
                    right: 24.0,
                    bottom: if props.is_fullscreen { 28.0 } else { 18.0 },
                    left: 24.0,
                });

            stack![viewport, overlay]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            viewport.into()
        }
    } else {
        viewport.into()
    };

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
                        props.i18n.t("player.pause")
                    } else {
                        props.i18n.t("player.play")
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
                    .width(Length::Fixed(88.0)),
                text(format!("{}%", (props.volume * 100.0).round() as u8))
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY)
                    .width(Length::Fixed(36.0)),
                button(
                    text(if props.show_subtitles && props.has_subtitle_cues {
                        format!("{} ✓", props.i18n.t("player.captions"))
                    } else {
                        props.i18n.t("player.captions").to_string()
                    })
                    .size(TEXT_META)
                    .shaping(text::Shaping::Advanced),
                )
                .on_press(Message::PlayerToggleSubtitles)
                .padding([6, 10])
                .style(theme::tag_chip_style(
                    props.show_subtitles && props.has_subtitle_cues
                )),
                button(
                    text(if props.show_notes_panel {
                        props.i18n.t("player.hide_panel")
                    } else {
                        props.i18n.t("player.notes_ai")
                    })
                    .size(TEXT_META),
                )
                .on_press(Message::PlayerToggleNotesPanel)
                .padding([6, 10])
                .style(theme::tag_chip_style(props.show_notes_panel)),
                button(
                    text(if props.is_fullscreen {
                        props.i18n.t("player.exit_fullscreen")
                    } else {
                        props.i18n.t("player.fullscreen")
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

    let mut left_column = column![video_stage, controls]
        .spacing(SPACE_MD)
        .width(Length::Fill)
        .height(Length::Fill);

    if !props.is_fullscreen && !props.is_preview {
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
        let side_panel = right_side_column(&props);
        stage_row = stage_row.push(side_panel);
    }

    if props.is_fullscreen {
        let mut fs_layout = column![]
            .spacing(SPACE_SM)
            .width(Length::Fill)
            .height(Length::Fill);
        if let Some(banner) = props.banner {
            fs_layout = fs_layout.push(status_banner_bar(banner));
        }
        fs_layout = fs_layout.push(stage_row);

        return container(fs_layout)
            .padding(SPACE_SM)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_root_style)
            .into();
    }

    let i18n = props.i18n;
    let back_btn = button(
        text(if props.is_preview {
            i18n.t("player.back_to_search")
        } else {
            i18n.t("player.back")
        })
        .size(TEXT_META)
        .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::ClosePlayer)
    .padding([6, 12])
    .style(theme::secondary_button_style);

    let open_browser_btn = button(
        text(i18n.t("player.browser"))
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced),
    )
    .on_press(Message::OpenInBrowser(video.url.clone()))
    .padding([6, 10])
    .style(theme::secondary_button_style);

    let copy_btn = button(text(i18n.t("player.copy_link")).size(TEXT_META))
        .on_press(Message::CopyVideoUrl(video.url.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

    let decoded_title = decode_html_entities(&video.title);
    let decoded_channel = decode_html_entities(&video.channel_title);

    let mut header_bar = row![
        back_btn,
        column![
            text(decoded_title)
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            if props.is_preview {
                row![text(decoded_channel)
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),]
                .spacing(SPACE_SM)
                .align_y(Alignment::Center)
            } else {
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

                row![
                    text(decoded_channel)
                        .size(TEXT_META)
                        .color(theme::TEXT_SECONDARY),
                    subscribe_btn,
                ]
                .spacing(SPACE_SM)
                .align_y(Alignment::Center)
            },
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(SPACE_MD)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if props.is_preview {
        header_bar = header_bar.push(
            button(text(i18n.t("player.save_to_library")).size(TEXT_META))
                .on_press(Message::SavePreviewVideoToLibrary)
                .padding([7, 14])
                .style(theme::primary_button_style),
        );
    } else {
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

        let download_btn = button(
            text(i18n.t("card.download"))
                .size(TEXT_META)
                .shaping(text::Shaping::Advanced),
        )
        .on_press(Message::OpenDownloadModal(video.id.clone()))
        .padding([6, 10])
        .style(theme::secondary_button_style);

        header_bar = header_bar
            .push(catalog_pill)
            .push(fav_btn)
            .push(download_btn);
    }

    header_bar = header_bar.push(open_browser_btn).push(copy_btn);

    let mut main_layout = column![header_bar]
        .spacing(SPACE_MD)
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(banner) = props.banner {
        main_layout = main_layout.push(status_banner_bar(banner));
    }

    main_layout = main_layout.push(stage_row);

    container(main_layout)
        .padding(SPACE_LG)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_root_style)
        .into()
}

fn status_banner_bar<'a>(banner: &'a StatusBanner) -> Element<'a, Message> {
    container(
        row![
            text(&banner.message)
                .size(TEXT_META)
                .color(theme::TEXT_PRIMARY)
                .width(Length::Fill),
            button(text("×").size(TEXT_META).shaping(text::Shaping::Advanced))
                .on_press(Message::DismissBanner)
                .padding([2, 6])
                .style(theme::icon_button_style),
        ]
        .spacing(SPACE_SM)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([SPACE_SM, SPACE_MD])
    .width(Length::Fill)
    .style(theme::toast_style(banner.is_error))
    .into()
}

fn right_side_column<'a>(props: &PlayerViewProps<'a>) -> Element<'a, Message> {
    let i18n = props.i18n;
    if props.is_preview {
        return container(
            column![
                text(i18n.t("player.notes_ai"))
                    .size(TEXT_TITLE)
                    .color(theme::TEXT_PRIMARY),
                text(i18n.t("player.preview_panel_hint"))
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),
                button(text(i18n.t("player.save_to_library")).size(TEXT_BODY))
                    .on_press(Message::SavePreviewVideoToLibrary)
                    .padding([8, 14])
                    .width(Length::Fill)
                    .style(theme::primary_button_style),
            ]
            .spacing(SPACE_MD)
            .width(Length::Fill),
        )
        .padding(SPACE_LG)
        .width(Length::Fixed(SIDE_PANEL_WIDTH))
        .height(Length::Fill)
        .style(theme::card_style)
        .into();
    }

    let tab_bar = row![
        button(text(i18n.t("player.tab_notes")).size(TEXT_META))
            .on_press(Message::SelectSidePanelTab(SidePanelTab::Notes))
            .padding([5, 10])
            .style(if props.side_panel_tab == SidePanelTab::Notes {
                theme::primary_button_style
            } else {
                theme::secondary_button_style
            }),
        button(
            text(if props.transcript.is_some() {
                format!("{} ✓", i18n.t("player.tab_transcript"))
            } else {
                i18n.t("player.tab_transcript").to_string()
            })
            .size(TEXT_META)
            .shaping(text::Shaping::Advanced)
        )
        .on_press(Message::SelectSidePanelTab(SidePanelTab::Transcript))
        .padding([5, 10])
        .style(if props.side_panel_tab == SidePanelTab::Transcript {
            theme::primary_button_style
        } else {
            theme::secondary_button_style
        }),
        space::horizontal(),
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let top_half: Element<'a, Message> = match props.side_panel_tab {
        SidePanelTab::Notes => {
            notes_section(props.notes_content, props.notes_dirty, props.position_secs)
        }
        SidePanelTab::Transcript => transcript_section(
            props.transcript,
            props.is_transcribing,
            props.transcript_error,
        ),
    };

    let bottom_chat = ai_chat_section(
        props.ai_key_options.clone(),
        props.selected_ai_key.clone(),
        props.chat_history,
        props.chat_input,
        props.is_chat_loading,
        props.chat_error,
    );

    container(
        column![
            tab_bar,
            container(top_half)
                .width(Length::Fill)
                .height(Length::FillPortion(5)),
            rule::horizontal(1).style(theme::subtle_rule_style),
            container(bottom_chat)
                .width(Length::Fill)
                .height(Length::FillPortion(6)),
        ]
        .spacing(SPACE_SM)
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .padding(SPACE_MD)
    .width(Length::Fixed(SIDE_PANEL_WIDTH))
    .height(Length::Fill)
    .style(theme::card_style)
    .into()
}

fn notes_section<'a>(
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

    let top_row = row![
        button(text(format!("+ Carimbo [{}]", format_timestamp(position_secs))).size(11.0))
            .on_press(Message::InsertTimestampNote)
            .padding([4, 8])
            .style(theme::secondary_button_style),
        space::horizontal(),
        status_pill,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let editor = text_editor(notes_content)
        .placeholder("Escreva suas anotações sobre este vídeo...")
        .on_action(Message::PlayerNotesAction)
        .padding(SPACE_SM)
        .size(TEXT_META)
        .height(Length::Fill)
        .style(theme::notes_editor_style);

    let save_btn = button(text("Salvar Notas na Base").size(TEXT_META))
        .on_press_maybe(notes_dirty.then_some(Message::SaveVideoNotes))
        .padding([6, 12])
        .width(Length::Fill)
        .style(theme::primary_button_style);

    column![top_row, editor, save_btn]
        .spacing(SPACE_XS)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn transcript_section<'a>(
    transcript: Option<&'a VideoTranscript>,
    is_transcribing: bool,
    transcript_error: Option<&'a str>,
) -> Element<'a, Message> {
    let source_badge = match transcript {
        Some(tr) => container(text(tr.source.label()).size(10.0).color(theme::STATUS_OK))
            .padding([2, 8])
            .style(theme::pill_ok_style),
        None => container(
            text("Sem transcrição")
                .size(10.0)
                .color(theme::TEXT_SECONDARY),
        )
        .padding([2, 8])
        .style(theme::pill_neutral_style),
    };

    let controls = row![
        button(
            text(if is_transcribing {
                "Processando..."
            } else {
                "Extrair Legenda"
            })
            .size(11.0)
        )
        .on_press_maybe((!is_transcribing).then_some(Message::FetchTranscript { force_ai: false }))
        .padding([5, 8])
        .style(theme::primary_button_style),
        button(text("Transcrever c/ IA").size(11.0))
            .on_press_maybe(
                (!is_transcribing).then_some(Message::FetchTranscript { force_ai: true })
            )
            .padding([5, 8])
            .style(theme::secondary_button_style),
        space::horizontal(),
        source_badge,
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let body: Element<'a, Message> = if is_transcribing {
        container(
            text("Extraindo legenda do YouTube ou transcrevendo áudio via IA...")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        )
        .padding(SPACE_SM)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::inset_panel_style)
        .into()
    } else if let Some(tr) = transcript {
        scrollable(
            container(text(&tr.content).size(TEXT_META).color(theme::TEXT_PRIMARY))
                .padding(SPACE_SM)
                .width(Length::Fill),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable_style)
        .into()
    } else if let Some(err) = transcript_error {
        scrollable(
            container(
                column![
                    text("Não foi possível capturar a transcrição")
                        .size(TEXT_META)
                        .color(theme::ACCENT_RED),
                    text(err).size(11.0).color(theme::TEXT_PRIMARY),
                ]
                .spacing(SPACE_XS)
                .width(Length::Fill),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::toast_style(true)),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable_style)
        .into()
    } else {
        container(
            text("Clique em 'Extrair Legenda' para puxar a legenda do YouTube (com fallback automático para IA se não houver legenda).")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        )
        .padding(SPACE_SM)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::inset_panel_style)
        .into()
    };

    let mut content = column![controls]
        .spacing(SPACE_XS)
        .width(Length::Fill)
        .height(Length::Fill);

    if transcript.is_some() {
        if let Some(err) = transcript_error {
            content = content.push(
                container(text(err).size(11.0).color(theme::TEXT_PRIMARY))
                    .padding(SPACE_XS)
                    .width(Length::Fill)
                    .style(theme::toast_style(true)),
            );
        }
    }

    content.push(body).into()
}

fn ai_chat_section<'a>(
    ai_key_options: Vec<AiKeyOption>,
    selected_ai_key: Option<AiKeyOption>,
    chat_history: &'a [ChatMessage],
    chat_input: &'a str,
    is_chat_loading: bool,
    chat_error: Option<&'a str>,
) -> Element<'a, Message> {
    let has_keys = !ai_key_options.is_empty();

    let mut header = row![text("CHAT IA").size(11.0).color(theme::TEXT_SECONDARY)]
        .spacing(SPACE_XS)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if has_keys {
        header = header.push(
            pick_list(ai_key_options, selected_ai_key, Message::SelectActiveAiKey)
                .text_size(11.0)
                .padding([3, 6])
                .width(Length::Fill)
                .style(theme::folder_pick_list_style),
        );
    } else {
        header = header.push(space::horizontal());
    }

    header = header.push(
        button(text("⚙").size(11.0).shaping(text::Shaping::Advanced))
            .on_press(Message::OpenAiKeysModal)
            .padding([3, 6])
            .style(theme::secondary_button_style),
    );

    if !chat_history.is_empty() {
        header = header.push(
            button(text("Limpar").size(10.0))
                .on_press(Message::ClearVideoChat)
                .padding([3, 6])
                .style(theme::icon_button_style),
        );
    }

    let messages_area: Element<'a, Message> = if !has_keys {
        container(
            column![
                text("Nenhuma chave de IA configurada")
                    .size(TEXT_META)
                    .color(theme::TEXT_PRIMARY),
                text(
                    "Cadastre sua chave (Gemini, OpenAI, Groq...) para conversar sobre este vídeo."
                )
                .size(11.0)
                .color(theme::TEXT_SECONDARY),
                button(text("+ Configurar Chave de IA").size(TEXT_META))
                    .on_press(Message::OpenAiKeysModal)
                    .padding([6, 12])
                    .style(theme::primary_button_style),
            ]
            .spacing(SPACE_SM)
            .align_x(Alignment::Center),
        )
        .padding(SPACE_MD)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::inset_panel_style)
        .into()
    } else if chat_history.is_empty() {
        container(
            text("Faça perguntas sobre este vídeo! A IA usa o título, suas anotações e a transcrição salva.")
                .size(11.0)
                .color(theme::TEXT_SECONDARY),
        )
        .padding(SPACE_SM)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::inset_panel_style)
        .into()
    } else {
        let mut msg_list = column![].spacing(SPACE_XS).width(Length::Fill);
        for msg in chat_history {
            let (author, style_fn): (String, fn(&iced::Theme) -> container::Style) = match msg.role
            {
                ChatRole::User => ("Você".to_string(), theme::pill_accent_style),
                ChatRole::Assistant => (
                    msg.provider_name
                        .as_deref()
                        .map(|name| format!("IA • {name}"))
                        .unwrap_or_else(|| "IA".to_string()),
                    theme::inset_panel_style,
                ),
            };

            let bubble = container(
                column![
                    text(author).size(10.0).color(theme::TEXT_SECONDARY),
                    text(&msg.content)
                        .size(TEXT_META)
                        .color(theme::TEXT_PRIMARY),
                ]
                .spacing(2),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(style_fn);

            msg_list = msg_list.push(bubble);
        }

        if is_chat_loading {
            msg_list = msg_list.push(
                container(
                    text("IA pensando...")
                        .size(11.0)
                        .color(theme::TEXT_SECONDARY),
                )
                .padding(SPACE_SM)
                .width(Length::Fill)
                .style(theme::inset_panel_style),
            );
        }

        scrollable(msg_list)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(theme::subtle_scrollable_style)
            .into()
    };

    let input_row = row![
        text_input("Pergunte à IA sobre este vídeo...", chat_input)
            .id(chat_input_id())
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChatPrompt)
            .padding([6, 8])
            .size(TEXT_META)
            .width(Length::Fill)
            .style(theme::search_input_style),
        button(text(if is_chat_loading { "..." } else { "Enviar" }).size(TEXT_META))
            .on_press_maybe(
                (has_keys && !is_chat_loading && !chat_input.trim().is_empty())
                    .then_some(Message::SendChatPrompt)
            )
            .padding([6, 10])
            .style(theme::primary_button_style),
    ]
    .spacing(SPACE_XS)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut chat_col = column![header, messages_area]
        .spacing(SPACE_XS)
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(err) = chat_error {
        chat_col = chat_col.push(
            container(text(err).size(11.0).color(theme::TEXT_PRIMARY))
                .padding(SPACE_XS)
                .width(Length::Fill)
                .style(theme::toast_style(true)),
        );
    }

    chat_col.push(input_row).into()
}
