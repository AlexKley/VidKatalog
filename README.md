<p align="center">
  <img src="assets/vidkatalog-logo-pt.png" alt="VidKatalog — Sua Biblioteca de Vídeos" width="520" />
</p>

# VidKatalog

> 🌐 **Idioma / Language:** **Português (Brasil)** | [English](README.en.md)

> **Sua biblioteca local de vídeos, rápida e livre de distrações** — construído em **Rust**, **Iced 0.14**, **SQLite** e **GStreamer**.

O **VidKatalog** permite pesquisar, salvar, catalogar, assistir, legendar, transcrever, anotar, conversar com IA e baixar vídeos da web (com suporte integrado a links e busca do YouTube) diretamente no seu desktop, com **100% dos seus dados armazenados localmente em SQLite** e sem depender de feeds algorítmicos.

---

## Sumário

- [Funcionalidades](#funcionalidades)
- [Arquitetura e Stack Tecnológica](#arquitetura-e-stack-tecnológica)
- [Estrutura do Projeto](#estrutura-do-projeto)
- [Banco de Dados e Armazenamento Local](#banco-de-dados-e-armazenamento-local)
- [Pré-requisitos do Sistema](#pré-requisitos-do-sistema)
- [Instalação e Execução (Desenvolvimento)](#instalação-e-execução-desenvolvimento)
- [Configuração de Variáveis de Ambiente (.env)](#configuração-de-variáveis-de-ambiente-env)
- [Guia Rápido de Uso](#guia-rápido-de-uso)
- [Idiomas e Traduções Comunitárias (`locales/`)](#idiomas-e-traduções-comunitárias-locales)
- [Atalhos de Teclado](#atalhos-de-teclado)
- [Testes, Lint e Qualidade](#testes-lint-e-qualidade)
- [Geração de Releases (Linux AppImage, macOS e Windows)](#geração-de-releases-linux-appimage-macos-e-windows)
- [Documentação Técnica](#documentação-técnica)
- [Desenvolvimento Assistido por IA (Google Antigravity)](#desenvolvimento-assistido-por-ia-google-antigravity)
- [Privacidade, Segurança e Aviso Legal](#privacidade-segurança-e-aviso-legal)
- [Licença](#licença)

---

## Funcionalidades

### Organização e Curadoria
- **Catálogos Hierárquicos (`Catálogo`):** crie catálogos raiz e subcatálogos aninhados com contadores de vídeos, breadcrumb de navegação e movimentação instantânea entre catálogos.
- **Canais Inscritos (`Canais Inscritos`):** cadastre canais manualmente ou com 1 clique pelo botão `+ Inscrever` dentro do player e filtre sua biblioteca por canal.
- **Favoritos e Tags (`#tag`):** marque vídeos favoritos (`★`), adicione múltiplas tags normalizadas por vídeo e filtre rapidamente pelo topo da biblioteca.
- **Visualização em Grade ou Lista:** alterne entre cards ricos com miniaturas em cache local ou linhas compactas em tabela.

### Busca Híbrida (Local + YouTube)
- **Busca Local Instantânea:** pesquisa combinada por título, canal, `#tag` e conteúdo das anotações diretamente no SQLite.
- **Busca Integrada no YouTube (funciona com ou sem chave):** pesquise diretamente pela barra superior (**21 resultados** por consulta — grade completa 3×7 sem espaço vazio):
  - **Modo sem chave (`yt-dlp`):** funciona imediatamente out-of-the-box no AppImage/desktop sem precisar criar `.env` ou conta no Google Cloud.
  - **Modo YouTube Data API v3 (opcional):** configure sua `YOUTUBE_API_KEY` diretamente em **`⚙ Configurações → Chave API YouTube`** (ou via `.env`) para buscas mais rápidas e filtro nativo de idioma (`Todas as línguas`, Português, Inglês, Espanhol, Francês, Alemão e Japonês).
  - **Pré-visualização no Player Local (`▶ Assistir`):** assista a qualquer resultado diretamente no player nativo do aplicativo antes de decidir salvá-lo, com botão **`+ Salvar na Biblioteca`** no topo do player e retorno imediato para os resultados da busca.
  - **Salvamento individual ou em lote:** salve um vídeo específico ou todos os resultados da busca de uma só vez em um catálogo escolhido.
- **Importação Direta por URL:** adicione links do YouTube (`watch?v=`, `youtu.be/`, `shorts/`, `embed/`) pelo botão `+ Adicionar URL` ou pela barra inferior, com fallback automático via **oEmbed** caso não haja `YOUTUBE_API_KEY`.

### Player Nativo Integrado, Legendas e Anotações
- **Reprodução dentro do aplicativo:** player nativo embarcado usando **GStreamer** (decodificação de vídeo RGBA em tempo real) + **`yt-dlp`** para resolução de stream.
- **Controles completos:** Play/Pause, barra de progresso (seek), retroceder/avançar `±10s`, volume, mudo e modo **Tela Cheia** (`⛶ Tela Cheia`).
- **Legendas sincronizadas sobre o vídeo (`CC Legendas`):** exibe legendas sincronizadas na parte inferior do vídeo (em janela e em tela cheia) a partir dos timestamps `[MM:SS]` / `[HH:MM:SS]` da transcrição salva.
- **Painel de Anotações:** coluna lateral direita com editor de notas, botão **`+ Carimbo [MM:SS]`** para inserir o timestamp atual da reprodução e persistência vinculada ao `video_id` na base SQLite (`video_notes` + `videos.notes`).

### Transcrição e Chat com IA
- **Extração de Legendas (Multi-passo):** extrai primeiro legendas oficiais/manuais e depois a faixa original do vídeo (`.*-orig`) via `yt-dlp`, evitando bloqueios `HTTP 429` em traduções automáticas.
- **Transcrição de Áudio por IA (Fallback ou Sob Demanda):** se o vídeo não possuir legendas (ou ao clicar em `Transcrever c/ IA`), baixa o áudio temporariamente e transcreve via IA:
  - **Google Gemini:** suporte nativo a áudios curtos (`inline_data`) e **áudios longos acima de 14 MB via Gemini Files API** (limpeza automática do arquivo remoto após transcrever).
  - **OpenAI / Compatível (OpenAI Whisper, Groq Whisper, etc.):** compactação automática opcional para fala mono `16 kHz / 24 kbps` via `ffmpeg` quando o áudio excede 24 MB.
- **Múltiplas Chaves de IA Nomeadas (`⚙ Configurações → Chaves de IA`):** cadastre, **edite**, defina padrão e exclua várias chaves nomeadas para **Google Gemini** ou qualquer provedor **OpenAI-compatível** (OpenAI, Groq, OpenRouter, Ollama local).
- **Chat Contextual sobre o Vídeo (`CHAT IA`):** caixa de chat abaixo das anotações que envia à IA selecionada os metadados do vídeo, tags, suas anotações atuais e a transcrição salva; toda a conversa fica persistida no SQLite por `video_id`.

### Download Local, Exportação JSON, Idiomas e Ajuda
- **Download Local com Escolha de Qualidade:** baixe qualquer vídeo da biblioteca ou do player em **`Baixa (360p)`**, **`Média (720p)`** ou **`Alta (1080p+)`**, escolhendo a pasta de destino (padrão `~/Vídeos/VidKatalog` ou `~/Downloads/VidKatalog`), com atalhos para abrir a pasta ou o arquivo baixado.
- **Exportação Completa em JSON (`⚙ Configurações → Exportar JSON`):** exporta catálogos, canais inscritos, vídeos (com tags e notas), transcrições e histórico de conversas de IA para `~/Downloads/vidkatalog-export-<timestamp>.json` (chaves secretas de API **nunca** são exportadas).
- **Idiomas e Tradução Comunitária (`⚙ Configurações → Idioma / Tradução`):** suporte a arquivos JSON externos de tradução, já acompanhando **Português (Brasil)** (`locales/pt-BR.json`), **English** (`locales/en.json`) e um **modelo comunitário** (`locales/template.json`), além de alternar automaticamente o logotipo do cabeçalho entre PT e EN.
- **Menu Configurações e Tela de Ajuda (`? Ajuda`):** cabeçalho limpo com submenu popup de configurações e modal de ajuda integrado e traduzido.

---

## Arquitetura e Stack Tecnológica

O projeto segue **Clean Architecture** organizada em um Cargo Workspace de 3 crates com separação rígida de responsabilidades:

| Camada / Crate | Responsabilidade | Principais Tecnologias |
| :--- | :--- | :--- |
| **`yt-core`** | Modelos de domínio, parser de URLs, cliente HTTP (YouTube Data API v3 + oEmbed + fallback `yt-dlp`), cache local de miniaturas, resolução de streams e downloads (`yt-dlp`), extração/parse de legendas VTT/timestamps, cliente multi-provedor de IA e carregador de idiomas JSON | `reqwest` (rustls), `serde`, `serde_json`, `tokio`, `base64`, `url`, `thiserror` |
| **`yt-db`** | Conexão SQLite (WAL + Foreign Keys), migrations automáticas via `sqlx`, repositórios assíncronos (`Folder`, `Video`, `Channel`, `AiKey`, `Transcript`, `Chat`) e exportação `LibraryExport` | `sqlx` (`sqlite`, `migrate`, `runtime-tokio`) |
| **`yt-gui`** | Interface gráfica desktop em Dark Mode (The Elm Architecture: `App`, `Message`, `update`, `view`, `subscription`), player GStreamer embarcado e sistema de design fiel a `docs/06_Design_System.md` | `iced 0.14` (`tokio`, `image`), `gstreamer 0.23`, `gstreamer-app`, `gstreamer-video`, `open` |

---

## Estrutura do Projeto

```text
VidKatalog/
├── Cargo.toml                         # Workspace Rust e dependências compartilhadas
├── .env.example                       # Modelo de variáveis de ambiente
├── README.md                          # Documentação (Português)
├── README.en.md                       # Documentação (English)
├── assets/
│   ├── vidkatalog.svg                 # Ícone vetorial da aplicação
│   ├── vidkatalog.png                 # Ícone PNG (256x256) para janela e AppImage
│   ├── vidkatalog-logo-pt.png         # Logotipo completo (Português)
│   ├── vidkatalog-logo-en.png         # Logotipo completo (English)
│   └── vidkatalog.desktop             # Desktop entry Linux / AppImage
├── locales/
│   ├── pt-BR.json                     # Tradução Português (Brasil)
│   ├── en.json                        # Tradução English
│   └── template.json                  # Modelo padrão para traduções comunitárias
├── scripts/
│   ├── package-linux-appimage.sh      # Empacotador Linux AppImage (x86_64)
│   ├── package-macos.sh               # Empacotador macOS (.app + .dmg)
│   └── package-windows.ps1            # Empacotador Windows (.exe + DLLs GStreamer .zip)
├── .github/workflows/
│   └── release.yml                    # CI/CD multi-OS (Linux AppImage, macOS DMG, Windows EXE)
├── docs/                              # Especificações de produto, arquitetura, LLD e Design System
└── crates/
    ├── yt_core/src/
    │   ├── i18n.rs                    # Carregador de idiomas externos JSON + fallback embutido
    │   ├── models.rs                  # Entidades (Folder, Video, Channel, AiApiKey, LibraryExport...)
    │   ├── youtube_url.rs             # Parser de URLs e formatação ISO-8601
    │   ├── youtube_client.rs          # YouTube Data API v3 + oEmbed + busca sem chave via yt-dlp
    │   ├── thumbnail_cache.rs         # Cache local de thumbnails
    │   ├── stream_resolver.rs         # Resolução de stream de vídeo via yt-dlp
    │   ├── video_downloader.rs        # Download local em Baixa/Média/Alta via yt-dlp
    │   ├── transcript_extractor.rs    # Extração VTT multi-passo, áudio, parser de legendas sincronizadas
    │   └── ai_client.rs               # Cliente Gemini (Inline + Files API) e OpenAI-compatível
    ├── yt_db/
    │   ├── migrations/                # 4 migrations SQLite versionadas
    │   ├── src/db.rs                  # Conexão WAL/FK e export_library()
    │   ├── src/repositories/          # folder, video, channel, ai_key, transcript, chat
    │   └── tests/qa_integration.rs    # Suíte de testes de integração QA
    └── yt_gui/src/
        ├── app.rs                     # Estado global, update() assíncrono e view()
        ├── message.rs                 # Enum de eventos Elm Architecture
        ├── state.rs                   # Árvore de catálogos, filtros e seletores
        ├── player.rs                  # Engine de reprodução GStreamer (RGBA appsink)
        ├── theme.rs                   # Tokens e estilos do Design System Dark Mode
        └── components/                # header, sidebar, workspace, video_card, youtube_search, player_view, modals
```

---

## Banco de Dados e Armazenamento Local

Os dados são armazenados automaticamente no diretório local de dados do usuário:

- **Linux:** `~/.local/share/vidkatalog/library.db`
- **macOS:** `~/Library/Application Support/vidkatalog/library.db`
- **Windows:** `%LOCALAPPDATA%\vidkatalog\library.db`

### Tabelas SQLite (Migrations em `crates/yt_db/migrations/`)
1. `folders` — Catálogos e subcatálogos hierárquicos (`parent_id` com `ON DELETE CASCADE`).
2. `videos` — Metadados de vídeos, miniatura local, duração, favorito, `folder_id` e notas.
3. `video_tags` — Tags normalizadas vinculadas por `video_id`.
4. `channels` — Canais inscritos pelo usuário.
5. `video_notes` — Anotações dedicadas indexadas por `video_id` (sincronizadas com `videos.notes`).
6. `video_transcripts` — Transcrições salvas (`youtube_subtitles`, `ai_transcription`, `manual`) por `video_id`.
7. `video_chat_messages` — Histórico de perguntas e respostas do Chat IA por `video_id`.
8. `ai_api_keys` — Chaves nomeadas de IA, provedor, modelo de chat, modelo de transcrição, URL base e flag padrão.

**Outros diretórios locais:**
- **Cache de miniaturas:** `~/.cache/vidkatalog/thumbnails/` (Linux) / equivalente do SO.
- **Traduções externas:** `~/.local/share/vidkatalog/locales/` (Linux) / equivalente do SO.
- **Downloads de vídeos:** `~/Vídeos/VidKatalog/` (ou `~/Downloads/VidKatalog/`, configurável no modal de download).
- **Exportação JSON:** `~/Downloads/vidkatalog-export-<unix_timestamp>.json`.

---

## Pré-requisitos do Sistema

### 1. Rust Toolchain (para compilar a partir do código-fonte)
- **Rust 1.85+** (Edition 2021) com `cargo`, `rustfmt` e `clippy`.

### 2. Bibliotecas Nativas de Mídia (GStreamer) e Utilitários
O player integrado usa **GStreamer** e a resolução/download de vídeos usa **`yt-dlp`** (`ffmpeg` é altamente recomendado para mesclar MP4 em alta qualidade e compactar áudios longos para Whisper):

#### Linux (Ubuntu / Pop!_OS / Debian)
```bash
sudo apt update
sudo apt install -y \
  pkg-config \
  libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base \
  gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad \
  gstreamer1.0-libav \
  ffmpeg
```

Instale a versão mais recente do **`yt-dlp`** (o app prioriza `~/.local/bin/yt-dlp` automaticamente):
```bash
mkdir -p ~/.local/bin
curl -L https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp -o ~/.local/bin/yt-dlp
chmod +x ~/.local/bin/yt-dlp
```

#### macOS (Homebrew)
```bash
brew install pkg-config gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav yt-dlp ffmpeg
```

#### Windows
1. Instale o **GStreamer Runtime** e **Development** installers (MSVC ou MinGW x86_64) em [gstreamer.freedesktop.org/download](https://gstreamer.freedesktop.org/download/).
2. Adicione `C:\gstreamer\1.0\msvc_x86_64\bin` ao `PATH` e `C:\gstreamer\1.0\msvc_x86_64\lib\pkgconfig` ao `PKG_CONFIG_PATH`.
3. Instale `yt-dlp` e `ffmpeg` (ex.: `winget install yt-dlp.yt-dlp Gyan.FFmpeg`).

---

## Instalação e Execução (Desenvolvimento)

```bash
# 1. Clone o repositório
git clone <URL_DO_REPOSITORIO>
cd VidKatalog

# 2. Configure as variáveis de ambiente (opcional)
cp .env.example .env

# 3. Compile e execute em modo desenvolvimento
cargo run
```

Para build otimizado de produção:
```bash
cargo build --release
./target/release/yt-gui
```

---

## Configuração de Variáveis de Ambiente (`.env`)

Crie um arquivo `.env` na raiz do projeto (nunca commite este arquivo):

```dotenv
# Opcional: habilita busca mais rápida via YouTube Data API v3 e filtro nativo por idioma.
# Sem essa chave, a busca funciona via yt-dlp e a importação por URL funciona via oEmbed.
YOUTUBE_API_KEY=sua_chave_youtube_data_api_v3
```

Você também pode configurar a `YOUTUBE_API_KEY` diretamente pela interface em **`⚙ Configurações → Chave API YouTube`**.  
As **chaves de IA** (Gemini, OpenAI, Groq, OpenRouter, Ollama) são gerenciadas diretamente em **`⚙ Configurações → Chaves de IA`** e salvas no banco SQLite local.

---

## Guia Rápido de Uso

1. **Criar Catálogos:** clique em `+ Novo` na seção `CATÁLOGO` da barra lateral para criar catálogos raiz ou subcatálogos.
2. **Adicionar Vídeos:**
   - Clique em **`+ Adicionar URL`** no topo (ou use a barra rápida no rodapé) para salvar um link com catálogo, tags e anotações iniciais.
   - Ou alterne a busca no topo para **`YouTube`**, escolha o idioma desejado, pesquise (21 resultados em grade 3×7), pré-visualize com **`▶ Assistir`** e clique em **`+ Salvar`** (ou **`+ Salvar Busca no Catálogo`**).
3. **Assistir, Legendar e Anotar:**
   - Clique em **`▶ Assistir`** em qualquer vídeo.
   - Na coluna direita, alterne entre **`Anotações`** (use **`+ Carimbo [MM:SS]`** e **`Salvar Notas na Base`**) e **`Transcrição`** (use **`Extrair Legenda`** ou **`Transcrever c/ IA`**).
   - Ative **`CC Legendas`** na barra de controles para sobrepor as legendas sincronizadas no vídeo.
4. **Configurar IA e Usar o Chat:**
   - Abra **`⚙ Configurações → Chaves de IA`** e cadastre uma ou mais chaves nomeadas (ex.: `Gemini Pessoal` com `gemini-2.5-flash`, `Groq` com `https://api.groq.com/openai/v1`, ou `Ollama` com `http://localhost:11434/v1`).
   - Você pode editar modelo/nome/URL/chave a qualquer momento clicando em **`Editar`**.
   - Use a caixa **`CHAT IA`** abaixo das anotações para fazer perguntas sobre o vídeo.
5. **Baixar Vídeos Localmente:**
   - Clique em **`↓`** no card ou **`↓ Baixar`** no player, escolha **`Baixa (360p)`**, **`Média (720p)`** ou **`Alta (1080p+)`** e clique em **`↓ Baixar Vídeo`**.
6. **Exportar Dados em JSON:**
   - Abra **`⚙ Configurações → Exportar JSON`** para gerar um backup portátil completo em `~/Downloads/vidkatalog-export-<timestamp>.json`.

---

## Idiomas e Traduções Comunitárias (`locales/`)

O **VidKatalog** suporta arquivos externos de tradução em formato **JSON** para facilitar contribuições da comunidade sem precisar recompilar o aplicativo.

### Idiomas inclusos
- [`locales/pt-BR.json`](locales/pt-BR.json) — **Português (Brasil)** (padrão)
- [`locales/en.json`](locales/en.json) — **English**
- [`locales/template.json`](locales/template.json) — **Modelo oficial para novas traduções**

### Como adicionar ou testar uma nova tradução
1. No aplicativo, abra **`⚙ Configurações → Idioma / Tradução`** e clique em **`Abrir Pasta de Idiomas`** (o app cria automaticamente a pasta e grava a versão mais recente do `template.json`):
   - **Linux:** `~/.local/share/vidkatalog/locales/`
   - **macOS:** `~/Library/Application Support/vidkatalog/locales/`
   - **Windows:** `%LOCALAPPDATA%\vidkatalog\locales\`
2. Copie `template.json` para `<codigo-bcp47>.json` (por exemplo `es-ES.json`, `fr-FR.json`, `de-DE.json`).
3. Preencha os campos de cabeçalho (`code`, `name`, `native_name`, `author`) e traduza os valores dentro de `"strings"` (mantendo as chaves intactas).
4. Clique em **`Recarregar Traduções`** no modal de idioma e selecione o novo idioma na lista.

> **Fallback seguro:** qualquer chave ausente ou vazia em um arquivo comunitário usa automaticamente o texto de `pt-BR` como fallback, evitando telas quebradas mesmo em traduções parciais.

---

## Atalhos de Teclado

| Atalho | Ação |
| :--- | :--- |
| `Ctrl + F` | Foca imediatamente na barra de busca (sai do player se estiver aberto) |
| `Esc` | Fecha menu de Configurações ou modais abertos → sai da Tela Cheia → fecha o player → limpa filtros/busca |

---

## Testes, Lint e Qualidade

O workspace possui **84 testes automatizados** cobrindo `yt-core`, `yt-db` (unitários + integração QA) e `yt-gui` (transições de estado):

```bash
# Rodar toda a suíte de testes
cargo test

# Verificar lint (Clippy estrito)
cargo clippy --all-targets -- -D warnings

# Verificar formatação
cargo fmt --check

# Build de produção
cargo build --release
```

---

## Geração de Releases (Linux AppImage, macOS e Windows)

> **Nota técnica importante sobre empacotamento nativo:** como o `yt-gui` vincula bibliotecas C nativas do **GStreamer** (`pkg-config`) e backends gráficos nativos de cada sistema operacional (`Vulkan/OpenGL` no Linux, `Metal/AppKit` no macOS, `DirectX/WGL` no Windows), cada binário de release deve ser compilado em sua respectiva plataforma (localmente ou via CI/CD multi-OS).

### 1. Release Automatizada Multi-OS (GitHub Actions)
O workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) compila e empacota automaticamente os 3 alvos em runners nativos (**Ubuntu**, **macOS** e **Windows**) sempre que uma tag `v*` é publicada (ou via execução manual `workflow_dispatch`):

```bash
git tag v0.1.0
git push origin v0.1.0
```

Artefatos gerados automaticamente na Release:
- **Linux:** `VidKatalog-<versao>-x86_64.AppImage`
- **macOS (Apple Silicon & Intel):** `VidKatalog-<versao>-macos-arm64.dmg` e `VidKatalog-<versao>-macos-x86_64.dmg`
- **Windows:** `VidKatalog-<versao>-windows-x86_64.zip` (contendo `VidKatalog.exe` + DLLs/plugins do GStreamer + `locales/`)

### 2. Empacotamento Local por Plataforma

#### Linux — AppImage (`x86_64`)
```bash
chmod +x scripts/package-linux-appimage.sh
./scripts/package-linux-appimage.sh
# Saída: dist/VidKatalog-0.1.0-x86_64.AppImage
```

#### macOS — `.app` e `.dmg` (executar em um Mac)
```bash
chmod +x scripts/package-macos.sh
./scripts/package-macos.sh
# Saída: dist/VidKatalog-0.1.0-macos-<arch>.dmg
```

#### Windows — `.exe` e `.zip` portátil (executar no PowerShell no Windows)
```powershell
.\scripts\package-windows.ps1
# Saída: dist\VidKatalog-0.1.0-windows-x86_64.exe e dist\VidKatalog-0.1.0-windows-x86_64.zip
```

---

## Documentação Técnica

Consulte a pasta `docs/` para as especificações completas do projeto:

- [`docs/01_Product_Brief.md`](docs/01_Product_Brief.md) — Visão de produto e fluxos principais
- [`docs/02_UX_UI_Guidelines.md`](docs/02_UX_UI_Guidelines.md) — Diretrizes de experiência e usabilidade
- [`docs/03_Architecture_Overview.md`](docs/03_Architecture_Overview.md) — Visão arquitetural e fronteiras do sistema
- [`docs/04_High_Level_Design.md`](docs/04_High_Level_Design.md) — Design de alto nível dos crates
- [`docs/05_Low_Level_Design.md`](docs/05_Low_Level_Design.md) — Estruturas internas, máquinas de estado e pipeline assíncrono
- [`docs/06_Design_System.md`](docs/06_Design_System.md) — Paleta Dark Mode, tipografia, espaçamento e componentes
- [`docs/07_Roadmap.md`](docs/07_Roadmap.md) — Roadmap e fases do projeto

---

## Desenvolvimento Assistido por IA (Google Antigravity)

Esta aplicação foi projetada, implementada, testada e documentada com o auxílio do **[Google Antigravity](https://antigravity.google/)** (ambiente agêntico de engenharia de software da Google DeepMind).

### Agentes e Capacidades Utilizadas
- **Antigravity (Agente Principal de Engenharia):** condução ponta a ponta da arquitetura Clean Architecture em Rust (`yt-core`, `yt-db`, `yt-gui`), migrations SQLite, integração com YouTube Data API v3 / oEmbed / `yt-dlp`, player nativo GStreamer, transcrição e chat multi-provedor de IA, sistema de tradução comunitária (`locales/`), suíte de 84 testes automatizados e empacotamento multiplataforma.
- **Subagente `research` (Análise de Codebase e Especificações):** inspeção de documentos de arquitetura (`docs/`), mapeamento de APIs e verificação de dependências em modo somente leitura.
- **Skill `iced` (`.agents/skills/iced`):** diretrizes idiomáticas para interfaces em Rust com Iced (The Elm Architecture — `App`, `Message`, `update`, `view`, `Task`, `Subscription` e estilização customizada).
- **Regras de Engenharia do Repositório (`AGENTS.md`):** garantia contínua de conformidade com o Design System (`docs/06_Design_System.md`), qualidade de código (`cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`) e histórico padronizado com Conventional Commits.

---

## Privacidade, Segurança e Aviso Legal

- **Local-First:** banco SQLite, cache de miniaturas, notas, transcrições e conversas ficam exclusivamente na sua máquina.
- **Segredos protegidos:** `.env` e credenciais locais são ignorados no `.gitignore`; a exportação JSON **exclui** todas as chaves de API cadastradas.
- **Zero telemetria:** o aplicativo só realiza conexões de rede quando você busca/importa vídeos, assiste/baixa conteúdo ou consulta explicitamente um provedor de IA configurado por você.
- **Aviso de Marca (Disclaimer):** o **VidKatalog** é um projeto independente e de código aberto, **sem qualquer afiliação, patrocínio ou endosso do YouTube ou da Google LLC**. *YouTube* é uma marca registrada da Google LLC.

---

## Licença

Distribuído sob a licença **MIT**. Consulte o arquivo [`LICENSE`](LICENSE) para mais detalhes.
