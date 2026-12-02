use iced::widget::{
    button, center, column, container, mouse_area, opaque, pick_list, row, space, stack, text,
    text_editor, text_input,
};
use iced::{Alignment, Element, Length};

use crate::app::modal_url_input_id;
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
