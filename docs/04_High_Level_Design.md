# 04. High-Level Design (Workspace Crates)

O projeto deve ser estruturado como um Cargo Workspace contendo três crates principais:

```text
youtube-organizer/
├── Cargo.toml          # Workspace definition
├── AGENTS.md           # Agent instructions
├── .env.example        # YOUTUBE_API_KEY=
├── docs/               # Project documentation
└── crates/
    ├── yt_gui/         # Binário principal e interface Iced
    ├── yt_core/        # Modelos, YouTube API client, Thumbnail cache
    └── yt_db/          # Conexão SQLite, migrations e repositórios