use iced::widget::{
    button, center, column, container, mouse_area, opaque, pick_list, row, rule, scrollable, space,
    stack, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length};
use yt_core::{AiApiKey, AiProvider, DownloadQuality};

use crate::app::{ai_key_name_input_id, modal_url_input_id};
use crate::message::Message;
use crate::state::FolderOption;
use crate::theme::{
    self, SPACE_LG, SPACE_MD, SPACE_SM, SPACE_XS, TEXT_BODY, TEXT_META, TEXT_TITLE,
};

pub fn modal_overlay<'a>(
    base: impl Into<Element<'a, Message>>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    stack![
        base.into(),
        opaque(
            mouse_area(
                container(center(opaque(content)))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(theme::modal_backdrop_style)
            )
            .on_press(Message::CloseModal)
        )
    ]
    .into()
}

pub struct AddUrlModalProps<'a> {
    pub url_input: &'a str,
    pub folder_options: Vec<FolderOption>,
    pub selected_catalog: FolderOption,
    pub tags_input: &'a str,
    pub notes_content: &'a text_editor::Content,
    pub is_ingesting: bool,
}

pub fn add_url_modal<'a>(props: AddUrlModalProps<'a>) -> Element<'a, Message> {
    let header = row![
        column![
            text("Adicionar Vídeo por URL")
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            text("Cole um link do YouTube para extrair metadados, cachear thumbnail e salvar.")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("×").size(TEXT_TITLE).shaping(text::Shaping::Advanced))
            .on_press(Message::CloseModal)
            .padding([4, 10])
            .style(theme::icon_button_style),
    ]
    .align_y(Alignment::Center);

    let url_field = column![
        text("URL do YouTube *")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        text_input(
            "https://www.youtube.com/watch?v=... ou https://youtu.be/...",
            props.url_input
        )
        .id(modal_url_input_id())
        .on_input(Message::ModalUrlChanged)
        .on_submit(Message::SubmitAddUrlModal)
        .padding([8, 12])
        .size(TEXT_BODY)
        .style(theme::search_input_style),
    ]
    .spacing(SPACE_XS);

    let catalog_and_tags = row![
        column![
            text("Catálogo")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            pick_list(
                props.folder_options,
                Some(props.selected_catalog),
                Message::ModalCatalogSelected
            )
            .text_size(TEXT_META)
            .padding([7, 10])
            .width(Length::Fill)
            .style(theme::folder_pick_list_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(2)),
        column![
            text("Tags iniciais (opcional)")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            text_input("ex: rust, iced, estudo", props.tags_input)
                .on_input(Message::ModalTagsChanged)
                .padding([8, 10])
                .size(TEXT_META)
                .style(theme::search_input_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(3)),
    ]
    .spacing(SPACE_MD)
    .width(Length::Fill);

    let notes_field = column![
        text("Anotações (opcional)")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        text_editor(props.notes_content)
            .placeholder("Resumo, motivo de salvar ou timestamps...")
            .on_action(Message::ModalNotesAction)
            .padding(SPACE_SM)
            .size(TEXT_BODY)
            .height(Length::Fixed(120.0))
            .style(theme::notes_editor_style),
    ]
    .spacing(SPACE_XS);

    let actions = row![
        space::horizontal(),
        button(text("Cancelar").size(TEXT_BODY))
            .on_press(Message::CloseModal)
            .padding([8, 14])
            .style(theme::secondary_button_style),
        button(
            text(if props.is_ingesting {
                "Importando..."
            } else {
                "Importar e Salvar"
            })
            .size(TEXT_BODY)
        )
        .on_press_maybe(
            (!props.is_ingesting && !props.url_input.trim().is_empty())
                .then_some(Message::SubmitAddUrlModal)
        )
        .padding([8, 16])
        .style(theme::primary_button_style),
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(
        column![header, url_field, catalog_and_tags, notes_field, actions]
            .spacing(SPACE_MD)
            .width(Length::Fill),
    )
    .padding(SPACE_LG)
    .width(Length::Fixed(560.0))
    .style(theme::modal_card_style)
    .into()
}

pub struct EditNotesModalProps<'a> {
    pub video_title: &'a str,
    pub channel_title: &'a str,
    pub notes_content: &'a text_editor::Content,
}

pub fn edit_notes_modal<'a>(props: EditNotesModalProps<'a>) -> Element<'a, Message> {
    let header = row![
        column![
            text("Editar Anotações")
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            text(format!("{} • {}", props.video_title, props.channel_title))
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("×").size(TEXT_TITLE).shaping(text::Shaping::Advanced))
            .on_press(Message::CloseModal)
            .padding([4, 10])
            .style(theme::icon_button_style),
    ]
    .align_y(Alignment::Center);

    let editor = text_editor(props.notes_content)
        .placeholder("Escreva suas anotações pessoais sobre este vídeo...")
        .on_action(Message::NotesModalAction)
        .padding(SPACE_SM)
        .size(TEXT_BODY)
        .height(Length::Fixed(220.0))
        .style(theme::notes_editor_style);

    let actions = row![
        space::horizontal(),
        button(text("Cancelar").size(TEXT_BODY))
            .on_press(Message::CloseModal)
            .padding([8, 14])
            .style(theme::secondary_button_style),
        button(text("Salvar Anotações").size(TEXT_BODY))
            .on_press(Message::SaveNotesModal)
            .padding([8, 16])
            .style(theme::primary_button_style),
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(
        column![header, editor, actions]
            .spacing(SPACE_MD)
            .width(Length::Fill),
    )
    .padding(SPACE_LG)
    .width(Length::Fixed(540.0))
    .style(theme::modal_card_style)
    .into()
}

pub struct AiKeysModalProps<'a> {
    pub keys: &'a [AiApiKey],
    pub editing_key_id: Option<i64>,
    pub name_input: &'a str,
    pub provider: AiProvider,
    pub secret_input: &'a str,
    pub model_input: &'a str,
    pub transcription_model_input: &'a str,
    pub base_url_input: &'a str,
}

pub fn ai_keys_modal<'a>(props: AiKeysModalProps<'a>) -> Element<'a, Message> {
    let header = row![
        column![
            text("Chaves de API de IA")
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            text("Cadastre uma ou mais chaves nomeadas para transcrição de áudio e chat sobre vídeos.")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("×").size(TEXT_TITLE).shaping(text::Shaping::Advanced))
            .on_press(Message::CloseModal)
            .padding([4, 10])
            .style(theme::icon_button_style),
    ]
    .align_y(Alignment::Center);

    let mut list_col = column![].spacing(SPACE_XS).width(Length::Fill);
    if props.keys.is_empty() {
        list_col = list_col.push(
            container(
                text("Nenhuma chave cadastrada ainda. Adicione uma chave abaixo (ex.: Gemini, OpenAI, Groq ou Ollama).")
                    .size(TEXT_META)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::inset_panel_style),
        );
    } else {
        for key in props.keys {
            let status_el: Element<'a, Message> = if key.is_default {
                container(text("Padrão").size(10.0).color(theme::STATUS_OK))
                    .padding([3, 8])
                    .style(theme::pill_ok_style)
                    .into()
            } else {
                button(text("Tornar padrão").size(11.0))
                    .on_press(Message::SetDefaultAiKey(key.id))
                    .padding([4, 8])
                    .style(theme::secondary_button_style)
                    .into()
            };

            let is_editing = props.editing_key_id == Some(key.id);
            let edit_btn = button(text(if is_editing { "Editando" } else { "Editar" }).size(11.0))
                .on_press(Message::StartEditAiKey(key.id))
                .padding([4, 8])
                .style(theme::tag_chip_style(is_editing));

            let item = container(
                row![
                    column![
                        row![
                            text(&key.name).size(TEXT_BODY).color(theme::TEXT_PRIMARY),
                            container(
                                text(key.provider.as_str())
                                    .size(10.0)
                                    .color(theme::TEXT_SECONDARY)
                            )
                            .padding([1, 6])
                            .style(theme::pill_neutral_style),
                        ]
                        .spacing(SPACE_XS)
                        .align_y(Alignment::Center),
                        text(format!(
                            "Modelo: {} • Transcrição: {} • Chave: {}",
                            key.model,
                            key.effective_transcription_model(),
                            key.masked_key()
                        ))
                        .size(11.0)
                        .color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    status_el,
                    edit_btn,
                    button(text("×").size(TEXT_BODY).shaping(text::Shaping::Advanced))
                        .on_press(Message::DeleteAiKey(key.id))
                        .padding([4, 8])
                        .style(theme::danger_icon_button_style),
                ]
                .spacing(SPACE_SM)
                .align_y(Alignment::Center)
                .width(Length::Fill),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::inset_panel_style);

            list_col = list_col.push(item);
        }
    }

    let keys_list = scrollable(list_col)
        .height(Length::Fixed(165.0))
        .width(Length::Fill)
        .style(theme::subtle_scrollable_style);

    let name_and_provider = row![
        column![
            text("Nome da chave *")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            text_input("ex: Gemini Pessoal, Groq, OpenAI", props.name_input)
                .id(ai_key_name_input_id())
                .on_input(Message::AiKeyFormNameChanged)
                .padding([7, 10])
                .size(TEXT_META)
                .style(theme::search_input_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(2)),
        column![
            text("Provedor *")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            pick_list(
                &AiProvider::ALL[..],
                Some(props.provider),
                Message::AiKeyFormProviderSelected
            )
            .text_size(TEXT_META)
            .padding([7, 10])
            .width(Length::Fill)
            .style(theme::folder_pick_list_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::FillPortion(3)),
    ]
    .spacing(SPACE_SM)
    .width(Length::Fill);

    let is_editing_mode = props.editing_key_id.is_some();

    let secret_field = column![
        text(if is_editing_mode {
            "Nova Chave de API (opcional — deixe em branco para manter a atual)"
        } else {
            "Chave de API *"
        })
        .size(TEXT_META)
        .color(theme::TEXT_SECONDARY),
        text_input(
            if is_editing_mode {
                "Deixe vazio para manter a chave atual..."
            } else {
                "Cole sua API key aqui..."
            },
            props.secret_input
        )
        .secure(true)
        .on_input(Message::AiKeyFormSecretChanged)
        .on_submit(Message::SubmitNewAiKey)
        .padding([7, 10])
        .size(TEXT_META)
        .style(theme::search_input_style),
    ]
    .spacing(SPACE_XS);

    let models_row = row![
        column![
            text("Modelo de Chat")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            text_input(props.provider.default_chat_model(), props.model_input)
                .on_input(Message::AiKeyFormModelChanged)
                .on_submit(Message::SubmitNewAiKey)
                .padding([7, 10])
                .size(TEXT_META)
                .style(theme::search_input_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::Fill),
        column![
            text("Modelo de Transcrição")
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
            text_input(
                props.provider.default_transcription_model(),
                props.transcription_model_input
            )
            .on_input(Message::AiKeyFormTranscriptionModelChanged)
            .on_submit(Message::SubmitNewAiKey)
            .padding([7, 10])
            .size(TEXT_META)
            .style(theme::search_input_style),
        ]
        .spacing(SPACE_XS)
        .width(Length::Fill),
    ]
    .spacing(SPACE_SM)
    .width(Length::Fill);

    let base_url_field = column![
        text("URL Base (opcional — para Groq, OpenRouter, Ollama)")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        text_input(props.provider.default_base_url(), props.base_url_input)
            .on_input(Message::AiKeyFormBaseUrlChanged)
            .on_submit(Message::SubmitNewAiKey)
            .padding([7, 10])
            .size(TEXT_META)
            .style(theme::search_input_style),
    ]
    .spacing(SPACE_XS);

    let can_submit = !props.name_input.trim().is_empty()
        && (is_editing_mode || !props.secret_input.trim().is_empty());

    let mut form_heading = row![text(if is_editing_mode {
        "EDITANDO CHAVE / MODELO DE IA"
    } else {
        "NOVA CHAVE DE IA"
    })
    .size(11.0)
    .color(if is_editing_mode {
        theme::FAVORITE_AMBER
    } else {
        theme::TEXT_SECONDARY
    })]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if is_editing_mode {
        form_heading = form_heading.push(space::horizontal()).push(
            button(text("Cancelar edição").size(11.0))
                .on_press(Message::CancelEditAiKey)
                .padding([3, 8])
                .style(theme::secondary_button_style),
        );
    }

    let actions = row![
        space::horizontal(),
        button(text("Fechar").size(TEXT_BODY))
            .on_press(Message::CloseModal)
            .padding([8, 14])
            .style(theme::secondary_button_style),
        button(
            text(if is_editing_mode {
                "Salvar Alterações"
            } else {
                "+ Registrar Chave"
            })
            .size(TEXT_BODY)
        )
        .on_press_maybe(can_submit.then_some(Message::SubmitNewAiKey))
        .padding([8, 16])
        .style(theme::primary_button_style),
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(
        column![
            header,
            keys_list,
            rule::horizontal(1).style(theme::subtle_rule_style),
            form_heading,
            name_and_provider,
            secret_field,
            models_row,
            base_url_field,
            actions,
        ]
        .spacing(SPACE_SM)
        .width(Length::Fill),
    )
    .padding(SPACE_LG)
    .width(Length::Fixed(640.0))
    .style(theme::modal_card_style)
    .into()
}

pub struct DownloadVideoModalProps<'a> {
    pub video_title: &'a str,
    pub channel_title: &'a str,
    pub quality: DownloadQuality,
    pub output_dir: &'a str,
    pub is_downloading: bool,
    pub completed_path: Option<&'a str>,
    pub completed_size_bytes: Option<u64>,
    pub error: Option<&'a str>,
}

pub fn download_video_modal<'a>(props: DownloadVideoModalProps<'a>) -> Element<'a, Message> {
    let header = row![
        column![
            text("Baixar Vídeo Localmente")
                .size(TEXT_TITLE)
                .color(theme::TEXT_PRIMARY),
            text(format!("{} • {}", props.video_title, props.channel_title))
                .size(TEXT_META)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("×").size(TEXT_TITLE).shaping(text::Shaping::Advanced))
            .on_press(Message::CloseModal)
            .padding([4, 10])
            .style(theme::icon_button_style),
    ]
    .align_y(Alignment::Center);

    let mut quality_row = row![].spacing(SPACE_SM).width(Length::Fill);
    for option in DownloadQuality::ALL {
        let selected = option == props.quality;
        quality_row = quality_row.push(
            button(
                text(option.label())
                    .size(TEXT_BODY)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .on_press_maybe(
                (!props.is_downloading).then_some(Message::DownloadQualitySelected(option)),
            )
            .padding([10, 12])
            .width(Length::Fill)
            .style(theme::tag_chip_style(selected)),
        );
    }

    let quality_section = column![
        text("Qualidade do vídeo")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        quality_row,
        text(props.quality.description())
            .size(11.0)
            .color(theme::TEXT_SECONDARY),
    ]
    .spacing(SPACE_XS)
    .width(Length::Fill);

    let dir_field = column![
        text("Pasta de destino")
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        text_input("/caminho/para/downloads", props.output_dir)
            .on_input(Message::DownloadDirChanged)
            .padding([8, 10])
            .size(TEXT_META)
            .style(theme::search_input_style),
    ]
    .spacing(SPACE_XS)
    .width(Length::Fill);

    let mut content = column![header, quality_section, dir_field]
        .spacing(SPACE_MD)
        .width(Length::Fill);

    if let Some(err) = props.error {
        content = content.push(
            container(text(err).size(TEXT_META).color(theme::TEXT_PRIMARY))
                .padding(SPACE_SM)
                .width(Length::Fill)
                .style(theme::toast_style(true)),
        );
    }

    if let Some(path) = props.completed_path {
        let size_label = props
            .completed_size_bytes
            .filter(|size| *size > 0)
            .map(|bytes| format!(" ({:.1} MB)", bytes as f64 / (1024.0 * 1024.0)))
            .unwrap_or_default();
        let folder_to_open = std::path::Path::new(path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| props.output_dir.to_string());

        content = content.push(
            container(
                column![
                    text(format!("Download concluído{size_label}"))
                        .size(TEXT_META)
                        .color(theme::STATUS_OK),
                    text(path).size(11.0).color(theme::TEXT_SECONDARY),
                    row![
                        button(text("Abrir Pasta").size(11.0))
                            .on_press(Message::OpenLocalPath(folder_to_open))
                            .padding([5, 10])
                            .style(theme::secondary_button_style),
                        button(text("Abrir Arquivo").size(11.0))
                            .on_press(Message::OpenLocalPath(path.to_string()))
                            .padding([5, 10])
                            .style(theme::secondary_button_style),
                    ]
                    .spacing(SPACE_XS),
                ]
                .spacing(SPACE_XS),
            )
            .padding(SPACE_SM)
            .width(Length::Fill)
            .style(theme::pill_ok_style),
        );
    }

    let can_download = !props.is_downloading && !props.output_dir.trim().is_empty();
    let actions = row![
        space::horizontal(),
        button(text("Fechar").size(TEXT_BODY))
            .on_press(Message::CloseModal)
            .padding([8, 14])
            .style(theme::secondary_button_style),
        button(
            text(if props.is_downloading {
                "Baixando vídeo..."
            } else {
                "↓ Baixar Vídeo"
            })
            .size(TEXT_BODY)
            .shaping(text::Shaping::Advanced),
        )
        .on_press_maybe(can_download.then_some(Message::StartVideoDownload))
        .padding([8, 16])
        .style(theme::primary_button_style),
    ]
    .spacing(SPACE_SM)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    content = content.push(actions);

    container(content)
        .padding(SPACE_LG)
        .width(Length::Fixed(560.0))
        .style(theme::modal_card_style)
        .into()
}
