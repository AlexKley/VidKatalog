# 03. Architecture Overview

## Stack Tecnológica
- **Linguagem:** Rust (Edition 2021+)
- **Interface Gráfica (GUI):** `iced` (v0.13+)
- **Banco de Dados Local:** SQLite via `sqlx` (com migrações embutidas)
- **Cliente HTTP / Async:** `tokio` + `reqwest` + `serde_json`
- **Cache de Imagens:** Armazenamento em disco local (`dirs::data_local_dir()`) para thumbnails.

## Fronteiras do Sistema
- **Camada de Apresentação (`yt_gui`):** Totalmente reativa seguindo a arquitetura Elm (Model-View-Update) do Iced. Não realiza queries SQL diretamente.
- **Camada de Domínio (`yt_core`):** Contém regras de negócio, modelos de domínio (`Video`, `Folder`), cliente da API do YouTube e gerenciador de cache de thumbnails.
- **Camada de Persistência (`yt_db`):** Abstração sobre SQLite responsável pelo CRUD de pastas, vídeos, favoritos e relacionamento N:N ou 1:N.