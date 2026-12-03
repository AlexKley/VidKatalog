mod app;
mod components;
mod message;
mod player;
mod state;
mod theme;

use app::App;

pub fn main() -> iced::Result {
    let icon =
        iced::window::icon::from_file_data(include_bytes!("../../../assets/vidkatalog.png"), None)
            .ok();

    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 820.0),
            icon,
            ..Default::default()
        })
        .run()
}
