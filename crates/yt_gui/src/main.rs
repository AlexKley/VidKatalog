mod app;
mod components;
mod message;
mod player;
mod state;
mod theme;

use app::App;

pub fn main() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .window_size((1280.0, 820.0))
        .run()
}
