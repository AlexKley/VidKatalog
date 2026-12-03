use iced::widget::{column, container, image, mouse_area, progress_bar, space, text};
use iced::{Alignment, ContentFit, Element, Length};
use yt_core::I18n;

use crate::components::header;
use crate::message::Message;
use crate::theme::{self, SPACE_MD, SPACE_SM, TEXT_META};

pub struct SplashProps<'a> {
    pub i18n: &'a I18n,
    pub progress: f32,
    pub db_ready: bool,
}

pub fn view<'a>(props: SplashProps<'a>) -> Element<'a, Message> {
    let i18n = props.i18n;
    let logo = image(header::brand_logo_handle(i18n.active_code()))
        .width(Length::Fixed(440.0))
        .height(Length::Fixed(146.0))
        .content_fit(ContentFit::Contain);

    let bar = progress_bar(0.0..=1.0, props.progress.clamp(0.0, 1.0))
        .length(Length::Fixed(300.0))
        .girth(Length::Fixed(5.0))
        .style(theme::splash_progress_bar_style);

    let status_label = if props.db_ready {
        i18n.t("splash.ready")
    } else {
        i18n.t("splash.loading")
    };

    let version_text = format!("v{}", env!("CARGO_PKG_VERSION"));

    let center_block = column![
        space::vertical(),
        logo,
        bar,
        text(status_label)
            .size(TEXT_META)
            .color(theme::TEXT_SECONDARY),
        space::vertical(),
        text(version_text).size(11.0).color(theme::TEXT_SECONDARY),
    ]
    .spacing(SPACE_MD)
    .align_x(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill);

    let surface = container(center_block)
        .padding([SPACE_MD, SPACE_SM])
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(theme::splash_root_style);

    mouse_area(surface).on_press(Message::DismissSplash).into()
}
