## Documents

In the `docs/` folder, there are the documents with the definition, architecture, and the details of the implementation. You should read all of them to understand the project context before writing or modifying code.

### Product Brief
- `docs/01_Product_Brief.md` - Overview of the project, its core value proposition, and core user workflows (local YouTube organizer).
- `docs/02_UX_UI_Guidelines.md` - Guidelines for the user experience workflows and user interface principles.

### Architecture & Engineering
- `docs/03_Architecture_Overview.md` - High-level context of the tech stack (Rust, Iced, SQLite, YouTube Data API / yt-dlp) and system boundaries.
- `docs/04_High_Level_Design.md` - Structural architecture of the system, detailing the workspace crates (`yt_gui`, `yt_core`, `yt_db`) and external integration strategy.
- `docs/05_Low_Level_Design.md` - Deep dive into internal components, data structures, UI state machines, and the async processing pipeline.

### UI & Styling
- `docs/06_Design_System.md` - Central source of truth for UI styling, containing color tokens, typography, spacing, and component definitions.

### Planning
- `docs/07_Roadmap.md` - Phased execution plan and upcoming milestones for the project.

## Skills & Agent Capabilities
- **`iced-precision-ui` (UI Development):** Whenever creating, styling, or refactoring screens, sidebars, video cards, search inputs, modals, or custom themes in the `yt_gui` crate (Iced 0.13+), you MUST load and follow the architectural and componentization patterns from the `iced-precision-ui` skill.
- **Scope Override:** Ignore any references to `slicer_gui` or 3D slicing domain specifics inside `iced-precision-ui`, applying its structural Iced 0.13+ patterns exclusively to `yt_gui`.
- **Visual Precedence:** In case of conflict between visual tokens in `iced-precision-ui` and `docs/06_Design_System.md`, `docs/06_Design_System.md` takes precedence for colors, typography, and layout dimensions.

## Docker Execution
To run auxiliary services or containerized builds, use:
- `docker compose up --build`
- `docker compose down`

## Tasks Execution
To execute the tasks, use the following commands:
- `cargo clippy` - Lint the project
- `cargo fmt --check` - Check code formatting
- `cargo test` - Test the project
- `cargo build` - Build the project
- `cargo run` - Run the project in development mode

## Testing Guidelines
- Always run the tests (`cargo test`) before making any changes in the project.
- Always run the tests (`cargo test`) after making any changes in the project.

## Design
All visual guidelines, color palettes, and component behaviors are documented in `docs/06_Design_System.md`. Always reference this document alongside the `iced-precision-ui` skill when building UI components in Iced.

## Environment Variables
The environment variables (such as `YOUTUBE_API_KEY`) are stored in the `.env` file. Do not commit the `.env` file to the repository.

## Naming Conventions
- Always use `PascalCase` for structs, enums, traits, type aliases, and component names.
- Always use `snake_case` for function names, methods, variables, modules, and file names.
- Always use `kebab-case` for crate/package names.
- Always use `UPPER_SNAKE_CASE` for constants and statics.

## Commit Messages & Github Flow
- Always use the conventional commits format (`feat:`, `fix:`, `chore:`, `refactor:`).
- Always create a new branch and a Pull Request for each feature, bug fix, refactor, or chore.

## Planning
The planning and the detailed documentation of specific features stay in the `docs/plans/` folder.