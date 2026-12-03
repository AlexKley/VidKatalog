# Relatório de Auditoria de Segurança — VidKatalog (BeyondYouTube)

- **Data:** 2026-12-03
- **Branch de Auditoria e Remediação:** `security/audit-fixes` (derivada de `refactor/rebrand-vidkatalog`)
- **Escopo:** Workspace completo (`crates/yt_core`, `crates/yt_db`, `crates/yt_gui`), dependências (`Cargo.toml`, `Cargo.lock`), pipeline de release (`.github/workflows/release.yml`, `scripts/*`) e gestão de segredos (`.env`, `.gitignore`, histórico Git).
- **Status das Correções:** **Remediado na branch `security/audit-fixes`** (todas as fases aplicadas e validadas por **104/104 testes automatizados**, `cargo clippy --all-targets` sem avisos e `cargo fmt --check` limpo).

---

## 1. Resumo Executivo

O projeto **VidKatalog** apresenta uma base de engenharia sólida em diversos aspectos fundamentais de segurança em Rust:
- **Zero blocos `unsafe`** em todo o workspace.
- **100% das queries SQL (`yt_db`) parametrizadas** via `sqlx` (`?1`, `?2`, ...) com escape apropriado de wildcards `LIKE` (`ESCAPE '\'`), neutralizando SQL Injection clássico.
- **Proteção efetiva contra Path Traversal no `ThumbnailCache`**, pois `validate_video_id` restringe o identificador a exatamente 11 caracteres ASCII `[A-Za-z0-9_-]` e a extensão a `jpg`/`webp`/`png`.
- **`.env` e `client_secret_*.json` protegidos no `.gitignore`** e ausentes do histórico do Git; exportação JSON (`export_library`) exclui explicitamente chaves de API.
- **Stack TLS moderna (`rustls`)** sem dependência nativa de OpenSSL.

A auditoria identificou e **remediou na branch `security/audit-fixes`** vulnerabilidades envolvendo **injeção de argumentos em processos externos (`yt-dlp`)**, **abertura não validada de URIs/caminhos (`open::that_detached`)**, **SSRF sem allowlist no cache de thumbnails**, **vazamento de chaves de API em mensagens de erro exibidas na UI**, **armazenamento de chaves de IA sem restrição de permissão no SQLite**, **panic por integer overflow em parser de transcrições** e **lacunas de integridade na cadeia de suprimentos de CI/CD**.

### Distribuição de Achados por Severidade e Status

| Severidade | Quantidade | IDs | Status (`security/audit-fixes`) |
| :--- | :---: | :--- | :--- |
| **Crítica** | 1 | `SEC-01` | ✅ Remediado + teste de regressão |
| **Alta** | 4 | `SEC-02`, `SEC-03`, `SEC-04`, `SEC-05` | ✅ Remediado + testes de regressão *(cofre OS `keyring` opcional para evolução futura)* |
| **Média** | 3 | `SEC-06`, `SEC-07`, `SEC-08` | ✅ Remediado + testes de regressão *(SHA pinning de Actions recomendado no próximo PR)* |
| **Baixa** | 2 | `SEC-09`, `SEC-10` | ✅ Remediado + testes de regressão |
| **Informativa** | 1 | `SEC-11` | ✅ Verificado + `sqlx` ajustado com `default-features = false` |

---

## 2. Fronteiras de Confiança (Threat Model)

```text
[Entradas Externas / Não Confiáveis]
  ├── URLs coladas pelo usuário (Quick URL / Modal)
  ├── Respostas remotas (YouTube Data API v3, oEmbed, yt-dlp JSON, VTT, APIs de IA)
  ├── Banco SQLite local (library.db — pode ser importado, compartilhado ou adulterado)
  ├── Arquivos de idioma externos (./locales/*.json, ~/.local/share/vidkatalog/locales/*.json)
  └── Variáveis de ambiente / .env no CWD
           │
           ▼
[Fronteiras Críticas do Sistema]
  ├── yt_gui  ──► open::that_detached() (SO/Browser/ShellExecute) & GStreamer playbin
  ├── yt_core ──► Command::new(yt-dlp / ffmpeg) & reqwest::Client (HTTP/HTTPS + API Keys)
  └── yt_db   ──► sqlx::SqlitePool (library.db + ai_api_keys)
```

O principal erro arquitetural observado é **confiar implicitamente em dados lidos do SQLite (`videos.url`, `videos.thumbnail_url`, `ai_api_keys.base_url`) e de respostas remotas (`file.name`, `thumbnail_url`, VTT)** ao cruzar fronteiras sensíveis (execução de subprocessos, abertura no SO, requisições HTTP autenticadas).

---

## 3. Análise de Dependências (Supply Chain)

> **Nota de ambiente:** `cargo-audit` não estava instalado no ambiente local (`which cargo-audit` retornou ausente). A inspeção foi realizada manualmente sobre `Cargo.toml`, `Cargo.lock` (629 pacotes resolvidos), `cargo tree`, `.github/workflows/release.yml` e `scripts/*`.

### Versões Críticas Inspecionadas e Remediação do `cargo audit` (GitHub Actions)

Na execução do novo gate `security-checks` (`cargo audit`) no GitHub Actions, foram identificadas **2 vulnerabilidades bloqueantes** e **1 crate yanked**, todas **corrigidas nesta branch**:

| Crate | Antes | Depois | Advisory | Status |
| :--- | :--- | :--- | :--- | :--- |
| `sqlx` / `libsqlite3-sys` | `0.8.6` / `0.30.1` | **`0.9.1` / `0.40.0`** | `RUSTSEC-2026-0459` (CVE-2026-119375, CVSS 6.8) | ✅ **Corrigido** (SQLite >= 3.54.0 + `SqlSafeStr` em compile-time) |
| `rsa` *(via `sqlx-mysql`)* | `0.9.10` | **Removido do `Cargo.lock`** | `RUSTSEC-2023-0071` (Marvin Attack, CVSS 5.9) | ✅ **Corrigido** (`sqlx 0.9` tornou `mysql-rsa` opcional) |
| `pin-project-lite` | `0.2.18` (yanked) | **`0.2.19`** | Warning `yanked` | ✅ **Corrigido** |
| `rustls` | `0.23.46` | **`0.23.47`** | Atualização preventiva | ✅ Atualizado |
| `reqwest` | `0.12.28` (`rustls-tls`) | `0.12.28` | Sem vulnerabilidades | ✅ OK |
| `iced` / `open` / `tokio` | `0.14.0` / `5.4.5` / `1.54.1` | `0.14.0` / `5.4.5` / `1.54.1` | Sem vulnerabilidades diretas | ✅ OK |
| `lru` *(transitiva via `iced_wgpu -> cryoglyph`)* | `0.16.4` | `0.16.4` | `RUSTSEC-2026-0253` (warning `unsound`) | ⚠️ Aguardando upstream `cryoglyph`/`iced` (`lru >= 0.18.4`); não explorável aqui (chaves de glifo sem `Drop` customizado que dê panic) |
| `paste`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive` | transitivas (`iced` / `gstreamer`) | — | Warnings `unmaintained` (sem upgrade upstream) | ℹ️ Monitoramento contínuo no CI (`cargo audit` aprova com 0 erros) |

---

## 4. Achados Detalhados

---

### [CRÍTICA] SEC-01 — Argument / Command Injection em Invocações de `yt-dlp`

- **CWE:** CWE-88 (Improper Neutralization of Argument Delimiters in a Command) / CWE-78
- **Arquivos e Linhas:**
  - `crates/yt_core/src/stream_resolver.rs:29-63` (`resolve_stream_url`)
  - `crates/yt_core/src/video_downloader.rs:71-125` (`download_video_locally`)
  - `crates/yt_core/src/transcript_extractor.rs:149-219` (`extract_youtube_subtitles`)
  - `crates/yt_core/src/transcript_extractor.rs:276-320` (`download_audio_for_transcription`)
  - `crates/yt_core/src/youtube_client.rs:394-401` (`search_via_yt_dlp` — ausência de `--` por defesa em profundidade)

#### Análise Técnica
Em todas as quatro funções que consomem `video_url`, o valor é passado diretamente ao binário `yt-dlp` como último argumento posicional **sem o delimitador de fim de opções (`--`)** e **sem validar se a URL pertence ao YouTube**:

- Em `stream_resolver.rs:30-44`, a única validação é `trimmed.is_empty()`.
- Em `video_downloader.rs:77-102` e `transcript_extractor.rs:153-181, 280-299`, apenas `video_id` é validado, enquanto `video_url` é repassado cru ao `yt-dlp`.
- Como `VideoRepository::create` (`crates/yt_db/src/repositories/video_repository.rs:52-57`) também não valida `url`, qualquer registro malicioso em `library.db` (ex.: banco compartilhado/restaurado ou adulterado) contendo `url` iniciando com `-` (como `--exec=...`, `--config-location=...`, `-a /etc/passwd`) faz o `yt-dlp` interpretar o valor como flag CLI. Em particular, a flag `--exec` do `yt-dlp` executa comandos arbitrários de shell (RCE local). Além disso, URLs não-YouTube permitem SSRF ou protocolos arbitrários via `yt-dlp`.

#### Prova de Conceito
- Confirmado via `crates/yt_db/tests/security_audit.rs::audit_sec01_sec02_sec09_db_currently_accepts_unvalidated_urls_and_ids`, demonstrando que `url = "--exec=benign_audit_marker"` é persistido sem validação na tabela `videos` e, ao clicar em **Assistir**, **Baixar Vídeo** ou **Extrair Legenda**, é encaminhado diretamente ao `Command::new(&binary).args(...)` sem `--`.

#### Plano de Correção
1. Em `resolve_stream_url`, `download_video_locally`, `extract_youtube_subtitles` e `download_audio_for_transcription`, extrair/validar o `video_id` com `extract_video_id` / `is_valid_video_id` e **sempre** derivar a URL segura via `canonical_video_url(&video_id)` (ignorando URLs arbitrárias).
2. Inserir explicitamente `"--"` imediatamente antes do argumento posicional em **todas** as chamadas ao `yt-dlp`:
   ```rust
   let video_id = extract_video_id(video_url)?;
   let safe_url = canonical_video_url(&video_id)?;
   // ...
   &["-g", "--no-playlist", "--no-warnings", "-f", FORMAT_SELECTOR, "--", &safe_url]
   ```

---

### [ALTA] SEC-02 — Abertura Não Validada de URIs e Caminhos Arbitrários via `open::that_detached`

- **CWE:** CWE-88 / CWE-78 / CWE-601 (Unsafe OS Handler Invocation)
- **Arquivos e Linhas:**
  - `crates/yt_gui/src/app.rs:2086-2094` (`Message::OpenInBrowser`)
  - `crates/yt_gui/src/app.rs:1086-1094` (`Message::OpenLocalPath`)
  - Chamadores: `crates/yt_gui/src/components/video_card.rs:127, 241`, `crates/yt_gui/src/components/player_view.rs:392`, `crates/yt_gui/src/components/youtube_search.rs:368`, `crates/yt_gui/src/components/modals.rs:618, 622`

#### Análise Técnica
`Message::OpenInBrowser(url)` invoca `open::that_detached(&url)` diretamente com `video.url` proveniente do banco SQLite sem validar esquema nem domínio. Em desktops Linux (`xdg-open`), macOS (`open`) e Windows (`ShellExecuteW`), `open::that_detached` não restringe o destino ao navegador HTTP(S):
- URIs `file:///...`, caminhos de executáveis locais (`/tmp/payload.sh`, `\\server\share\app.exe` no Windows) ou manipuladores de protocolo do SO (`ms-msdt:`, `search-ms:`, `smb://`, `javascript:`) são despachados ao sistema operacional, podendo levar à execução de código ou vazamento de credenciais NTLM no Windows.
- De forma análoga, `Message::OpenLocalPath(path)` encaminha qualquer string a `open::that_detached` sem validar que o alvo existe localmente ou que não é uma URI/executável arbitrário.

#### Prova de Conceito
- Confirmado via `crates/yt_db/tests/security_audit.rs::audit_sec01_sec02_sec09_db_currently_accepts_unvalidated_urls_and_ids`, onde um vídeo com `url = "file:///etc/passwd"` é gravado no banco e ligado diretamente ao botão `↗` (`Message::OpenInBrowser(video.url.clone())`).

#### Plano de Correção
1. Em `Message::OpenInBrowser(url)`, validar via `extract_video_id(&url).and_then(|id| canonical_video_url(&id))` e abrir **exclusivamente** a URL canônica `https://www.youtube.com/watch?v={id}`. Se inválida, retornar erro ao banner sem invocar `open::that_detached`.
2. Em `Message::OpenLocalPath(path)`, validar que `Path::new(&path)` é um caminho local existente (`exists()`), canonicalizado, sem prefixo de esquema URI (`://`), e restringir abertura direta de arquivos a diretórios ou extensões de mídia esperadas (`mp4`, `mkv`, `webm`, `m4a`, `mp3`).

---

### [ALTA] SEC-03 — SSRF e DoS de Memória/Disco no Download de Thumbnails (`ThumbnailCache`)

- **CWE:** CWE-918 (Server-Side Request Forgery) / CWE-770 (Allocation of Resources Without Limits)
- **Arquivos e Linhas:**
  - `crates/yt_core/src/thumbnail_cache.rs:21-31, 59-97` (`ThumbnailCache::new`, `get_or_download`)
  - `crates/yt_core/src/youtube_client.rs:225, 300, 348, 466-479` (propagação de `thumbnail_url` sem allowlist)

#### Análise Técnica
1. **SSRF:** `ThumbnailCache::get_or_download` valida `video_id`, mas executa `self.http.get(thumbnail_url).send().await?` para **qualquer** URL sem verificar esquema (`https://`) nem allowlist de domínios de CDN do YouTube (`i.ytimg.com`, `*.ytimg.com`, `img.youtube.com`, `*.ggpht.com`, `*.googleusercontent.com`). Além disso, o `reqwest::Client` usa política de redirect padrão (até 10 redirecionamentos), permitindo bypass de allowlist via HTTP `302` caso o redirect não seja validado.
2. **DoS de Memória/Disco:** `let bytes = response.bytes().await?;` (linha 88) carrega a resposta inteira em RAM sem limite máximo de bytes e grava diretamente em disco sem verificar *magic bytes* de imagem (`JPEG`/`PNG`/`WEBP`).

#### Prova de Conceito
- **Confirmado empiricamente** em `crates/yt_core/tests/security_audit.rs::audit_sec03_thumbnail_cache_allows_ssrf_to_arbitrary_loopback_host`: um servidor local em `http://127.0.0.1:<porta>/latest/meta-data/iam` recebeu a requisição HTTP de `ThumbnailCache::get_or_download` e teve seu conteúdo salvo em cache local.

#### Plano de Correção
1. Criar `validate_thumbnail_url(raw: &str)` exigindo esquema `https`, sem credenciais embutidas (`userinfo`), e host permitido (`i.ytimg.com`, subdomínios `*.ytimg.com`, `img.youtube.com`, `*.ggpht.com`, `*.googleusercontent.com`). Para testes unitários, expor um construtor `#[cfg(test)]` ou método explícito `allow_insecure_loopback_for_tests`.
2. Configurar `reqwest::redirect::Policy::custom` (ou `Policy::none()`) validando o host de cada destino de redirecionamento.
3. Limitar o corpo da resposta (ex.: `MAX_THUMBNAIL_BYTES = 5 * 1024 * 1024`) lendo em chunks (`response.chunk().await?`) e validar assinatura de imagem antes de gravar no disco.

---

### [ALTA] SEC-04 — Vazamento de `YOUTUBE_API_KEY` e Chaves Gemini em Erros da UI e `Debug`

- **CWE:** CWE-598 (Use of GET Request Method With Sensitive Query Strings) / CWE-209 (Information Exposure Through an Error Message) / CWE-532
- **Arquivos e Linhas:**
  - `crates/yt_core/src/error.rs:16-17` (`CoreError::Http(#[from] reqwest::Error)`)
  - `crates/yt_core/src/youtube_client.rs:66-72, 187, 197-202, 310-319, 360-368`
  - `crates/yt_core/src/ai_client.rs:146-152, 166-174, 222-227, 242-247, 272-278, 282-287, 396-402`
  - `crates/yt_core/src/models.rs:292-303, 336-345, 361-370` (`#[derive(Debug)]` expondo `api_key`)
  - `crates/yt_db/src/repositories/ai_key_repository.rs:6-17` (`AiApiKeyRow` com `#[derive(Debug)]`)
  - `crates/yt_gui/src/app.rs:400-404, 1592-1595, 1688-1691, 2173-2177, 2790-2798, 2836, 2857, 2963`

#### Análise Técnica
Tanto `YouTubeClient` quanto `AiClient` (provedor Gemini) enviam a chave secreta na query string (`?key=<SECRET>`). Quando ocorre erro de conexão, timeout, DNS ou decodificação, o operador `?` converte `reqwest::Error` em `CoreError::Http`. O `Display` padrão de `reqwest::Error` inclui a URL completa — **expondo a API key em texto claro diretamente no banner de erro da interface gráfica** (`self.set_error(...)`, `playback.chat_error`, `playback.transcript_error`).

Além disso, `YouTubeClient`, `AiApiKey`, `NewAiApiKey`, `UpdateAiApiKey` e `AiApiKeyRow` derivam `#[derive(Debug)]`, expondo as chaves em texto claro caso sejam impressas em logs ou backtraces de panic.

#### Prova de Conceito
- **Confirmado empiricamente** em `crates/yt_core/tests/security_audit.rs::audit_sec04_youtube_and_gemini_api_keys_leak_in_http_errors_and_debug`:
  - `yt_client.search_videos("rust", 5).await` retorna `CoreError::Http` cujo `.to_string()` contém `AIzaSy_AUDIT_FAKE_YT_SECRET_987654`.
  - `AiClient::new().ask_about_video(...)` retorna erro cujo `.to_string()` contém `AIzaSy_AUDIT_FAKE_GEMINI_SECRET_123`.
  - `format!("{yt_client:?}")` e `format!("{ai_key:?}")` expõem ambas as chaves em texto claro.

#### Plano de Correção
1. Enviar chaves Google (YouTube Data API v3 e Gemini API) exclusivamente pelo header HTTP `x-goog-api-key` em vez de query parameter `?key=`.
2. Sanitizar `reqwest::Error` na conversão para `CoreError::Http`:
   ```rust
   impl From<reqwest::Error> for CoreError {
       fn from(err: reqwest::Error) -> Self {
           CoreError::Http(err.without_url())
       }
   }
   ```
3. Implementar `std::fmt::Debug` manualmente em `YouTubeClient`, `AiApiKey`, `NewAiApiKey`, `UpdateAiApiKey` e `AiApiKeyRow`, substituindo `api_key` por `"[REDACTED]"`.

---

### [ALTA] SEC-05 — Chaves de IA em Texto Claro no SQLite sem Permissões Restritas & TOCTOU em `youtube_api_key.txt`

- **CWE:** CWE-312 (Cleartext Storage of Sensitive Information) / CWE-276 (Incorrect Default Permissions) / CWE-367 (TOCTOU)
- **Arquivos e Linhas:**
  - `crates/yt_db/migrations/20261202000004_transcripts_ai_chat.sql:31-41` (`ai_api_keys.api_key`)
  - `crates/yt_db/src/db.rs:40-53` (`Database::connect_file`)
  - `crates/yt_core/src/youtube_client.rs:40-55` (`save_youtube_api_key`)
  - `crates/yt_gui/src/app.rs:2650-2666, 2677-2690` (`migrate_legacy_data_between`, `initialize_database`)

#### Análise Técnica
- O arquivo `library.db` (junto aos arquivos `library.db-wal` e `library.db-shm`) armazena as chaves de API de IA (`ai_api_keys.api_key`) em texto claro e é criado com o umask padrão do sistema (normalmente `0644` no Linux/macOS, legível por outros usuários locais e backups não cifrados).
- Em `save_youtube_api_key` (`youtube_client.rs:49-54`), `std::fs::write(&path, value)` cria o arquivo primeiro com permissões padrão e só posteriormente chama `set_permissions(0o600)` — janela de corrida TOCTOU.
- Em `migrate_legacy_data_between` (`app.rs:2659-2665`), a cópia de `youtube_api_key.txt` e `library.db` não aplica restrição `0o600`.

#### Plano de Correção
1. **Curto prazo:** Criar o diretório `~/.local/share/vidkatalog` com permissão `0o700` (Unix) e criar `youtube_api_key.txt` atomicamente usando `std::fs::OpenOptions` + `OpenOptionsExt::mode(0o600)` antes de escrever os bytes. Aplicar `0o600` sobre `library.db`, `library.db-wal` e `library.db-shm` em `Database::connect_file` e após migração legada.
2. **Médio prazo (Recomendado):** Migrar armazenamento de segredos (`YOUTUBE_API_KEY` e `ai_api_keys.api_key`) para o cofre de credenciais do SO via crate `keyring` (Secret Service / GNOME Keyring, macOS Keychain, Windows Credential Manager), mantendo apenas o identificador/referência no SQLite.

---

### [MÉDIA] SEC-06 — SSRF, Injeção de Path na URL e Credenciais em Cleartext no `AiClient`

- **CWE:** CWE-918 / CWE-319 (Cleartext Transmission of Sensitive Information) / CWE-22
- **Arquivos e Linhas:**
  - `crates/yt_core/src/ai_client.rs:126-129, 163-165, 215-248, 256, 281-288, 301-304, 364-368, 414-417`
  - `crates/yt_db/src/repositories/ai_key_repository.rs:75-80, 168-174`

#### Análise Técnica
1. **Cleartext / SSRF via `base_url`:** `AiKeyRepository::create`/`update` e `AiClient` aceitam qualquer `base_url` (incluindo `http://` para hosts remotos), transmitindo `Bearer <API_KEY>` ou `?key=<API_KEY>` sem criptografia TLS, ou apontando para endpoints internos. (Nota: `http://localhost` / `http://127.0.0.1` / `http://[::1]` deve continuar permitido especificamente para Ollama/LLMs locais).
2. **Path Injection via `model`:** `format!("{base_url}/models/{model}:generateContent")` interpola `key.model` sem validação; um nome de modelo contendo `../`, `?` ou `#` altera a rota/query da requisição autenticada.
3. **Path Injection via resposta remota (`file.name`):** Em `transcribe_with_gemini_files_api` (`ai_client.rs:204-288`), o campo `file.name` retornado pelo servidor remoto é interpolado diretamente em `format!("{base_url}/{name}")` para requisições `GET` e `DELETE` contendo a chave de API. Um endpoint comprometido ou proxy malicioso pode redirecionar a chamada `DELETE` para outro recurso na mesma origem.

#### Plano de Correção
1. Validar `base_url` com `url::Url::parse`: exigir `https` para qualquer host não-loopback; permitir `http` apenas para `localhost`, `127.0.0.1` e `::1`; rejeitar `userinfo` embutido.
2. Validar `model` aceitando apenas `[A-Za-z0-9._:/-]` (proibindo `..`, `?`, `#`, whitespace).
3. Validar `file.name` na resposta da Gemini Files API garantindo prefixo `"files/"` seguido estritamente por `[A-Za-z0-9_-]+`.

---

### [MÉDIA] SEC-07 — Panic por Integer Overflow em Parser de Transcrições e Bounds/URI no Player GStreamer

- **CWE:** CWE-190 (Integer Overflow) / CWE-129 / CWE-248 (Uncaught Exception / Local DoS)
- **Arquivos e Linhas:**
  - `crates/yt_core/src/transcript_extractor.rs:124-147` (`parse_clock_to_secs`)
  - `crates/yt_gui/src/player.rs:48-54, 87-101` (`VideoPlayer::start` e callback `appsink::new_sample`)

#### Análise Técnica
1. **Overflow Panic (`transcript_extractor.rs:134, 143`):**
   ```rust
   Some((m * 60 + s) as f64)
   Some((h * 3600 + m * 60 + s) as f64)
   ```
   Ao contrário de `youtube_url.rs:149` (que usa `checked_mul`/`checked_add`), `parse_clock_to_secs` usa aritmética não verificada em `u64` sobre texto externo de transcrições/legendas. Uma linha `[18446744073709551615:00] texto` gera **panic imediato** em builds com `overflow-checks` (debug) ou wraparound silencioso em release.
2. **Bounds / Stride Panic em Callback FFI (`player.rs:89-101`):**
   - `let stride = frame.plane_stride()[0] as usize;` pode sofrer panic se `plane_stride()` estiver vazio ou converter um `i32` negativo em `usize` gigantesco (~`usize::MAX`), provocando panic/abort em `&data[start..start + row_bytes]` dentro da thread C do GStreamer.
   - `row_bytes * height as usize` e `&data[..row_bytes * height as usize]` não usam `checked_mul` nem `.get(...)`.
3. **Validação de URI no GStreamer (`player.rs:48-54`):** `playbin` recebe `stream_url` sem validar que o esquema é `https://` (ou `http://`), aceitando qualquer protocolo suportado pelos plugins GStreamer instalados (`file://`, `fd://`, etc.).

#### Prova de Conceito
- **Confirmado empiricamente** em `crates/yt_core/tests/security_audit.rs::audit_sec07_transcript_timestamp_overflow_triggers_debug_panic`: `std::panic::catch_unwind(|| parse_transcript_cues("[18446744073709551615:00] overflow payload"))` captura panic de overflow aritmético.

#### Plano de Correção
1. Substituir aritmética em `parse_clock_to_secs` por `checked_mul` e `checked_add`:
   ```rust
   let total = m.checked_mul(60)?.checked_add(s)?;
   Some(total as f64)
   ```
2. Em `player.rs:87-101`, validar `let stride_i32 = *frame.plane_stride().first().ok_or(gst::FlowError::Error)?;`, exigir `stride_i32 >= 0`, converter para `usize`, verificar `stride >= row_bytes`, calcular `total = row_bytes.checked_mul(height as usize)` e fatiar via `data.get(start..end).ok_or(gst::FlowError::Error)?`.
3. Validar em `VideoPlayer::start` que `stream_url` inicia estritamente com `https://` (via `url::Url::parse`).

---

### [MÉDIA] SEC-08 — Riscos na Cadeia de Suprimentos do Pipeline de Release e Empacotamento

- **CWE:** CWE-494 (Download of Code Without Integrity Check) / CWE-829
- **Arquivos e Linhas:**
  - `.github/workflows/release.yml:17-18, 33, 39, 56-57, 65, 74-75, 80-83, 93, 106, 115`
  - `scripts/package-linux-appimage.sh:64, 77-93`

#### Análise Técnica
1. **Binários baixados sem verificação SHA-256:**
   - `release.yml:33` baixa `https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp` (tag flutuante `latest`, sem hash) e o `package-linux-appimage.sh:45-47` empacota esse binário diretamente no AppImage publicado!
   - `release.yml:80-83` baixa instaladores `.msi` do GStreamer sem verificar checksum SHA-256.
   - `scripts/package-linux-appimage.sh:77-93` baixa `appimagetool` e `type2-runtime` da tag móvel `continuous` sem verificação de integridade ou assinatura GPG.
2. **GitHub Actions sem pinning de commit SHA:** `actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `actions/upload-artifact@v4`, `actions/download-artifact@v4` e `softprops/action-gh-release@v2` usam tags mutáveis em vez de commit SHAs completos.
3. **Ausência de `cargo audit` / `cargo deny` no CI:** Não há workflow automatizado verificando vulnerabilidades conhecidas em crates a cada PR/release.

#### Plano de Correção
1. Fixar versão explícita de `yt-dlp`, `appimagetool` e `type2-runtime` e validar `sha256sum -c` antes de executar ou empacotar qualquer artefato (incluindo os `.msi` do GStreamer no Windows).
2. Fixar todas as GitHub Actions por commit SHA de 40 caracteres com comentário da versão.
3. Adicionar job de CI executando `cargo audit` (ou `rustsec/audit-check`).

---

### [BAIXA] SEC-09 — Validação Incompleta de Esquema no Parser YouTube e na Persistência (`yt_core` / `yt_db`)

- **CWE:** CWE-20 (Improper Input Validation)
- **Arquivos e Linhas:**
  - `crates/yt_core/src/youtube_url.rs:32-56` (`extract_video_id`)
  - `crates/yt_db/src/repositories/video_repository.rs:52-57` (`VideoRepository::create`)
  - `crates/yt_db/src/repositories/channel_repository.rs:35-49` (`ChannelRepository::subscribe`)

#### Análise Técnica
- `extract_video_id` não verifica `parsed.scheme()`, aceitando entradas como `javascript://youtube.com/watch?v=dQw4w9WgXcQ`, `file://youtube.com/watch?v=dQw4w9WgXcQ` e URLs com userinfo (`https://attacker.example@www.youtube.com/watch?v=dQw4w9WgXcQ`). O risco direto é reduzido porque a função retorna apenas o ID de 11 caracteres, mas contraria o princípio de validação estrita.
- `VideoRepository::create` e `ChannelRepository::subscribe` não validam formato de `id` (`is_valid_video_id`) nem esquema/host de `url`/`thumbnail_url` na persistência.

#### Prova de Conceito
- Confirmado em `crates/yt_core/tests/security_audit.rs::audit_sec09_url_parser_currently_accepts_non_http_schemes_and_userinfo` e `crates/yt_db/tests/security_audit.rs::audit_sec01_sec02_sec09_db_currently_accepts_unvalidated_urls_and_ids`.

#### Plano de Correção
1. Em `extract_video_id`, exigir `matches!(parsed.scheme(), "http" | "https")` e `parsed.username().is_empty() && parsed.password().is_none()`.
2. Na camada `yt_db` (`VideoRepository::create`), validar `url` (esquema `https` + host YouTube) e `thumbnail_url` (quando presente) ou validar rigorosamente nas fronteiras de ingestão/consumo.

---

### [BAIXA] SEC-10 — Diretório Temporário Previsível, Carregamento de Arquivos do CWD e Leitura Repetida de Segredo em `view()`

- **CWE:** CWE-377 (Insecure Temporary File) / CWE-426 / CWE-400
- **Arquivos e Linhas:**
  - `crates/yt_core/src/transcript_extractor.rs:403-414` (`create_temp_work_dir`)
  - `crates/yt_core/src/i18n.rs:192-194, 217-224` (`locale_search_dirs`, `load_packs_from_dir`)
  - `crates/yt_core/src/youtube_client.rs:88` (`dotenvy::dotenv()`)
  - `crates/yt_gui/src/app.rs:2395` (`load_saved_youtube_api_key().is_some()` dentro de `view()`)

#### Análise Técnica
1. `create_temp_work_dir` usa `std::env::temp_dir().join(...)` + `create_dir_all`, o que não previne pré-criação/symlink em `/tmp` compartilhado e usa permissões default de umask.
2. `i18n.rs` escaneia `./locales/*.json` do diretório de trabalho atual sem limite de tamanho (DoS de memória com JSON gigante) e permite sobrescrever packs built-in (`pt-BR`, `en`).
3. `dotenvy::dotenv()` sobe diretórios ancestrais a partir do CWD buscando `.env`; se o binário for aberto a partir de um diretório não confiável (ex.: `~/Downloads`), um `.env` malicioso poderia injetar `YOUTUBE_API_KEY` ou outras variáveis de ambiente.
4. `app.rs:2395` lê o arquivo `youtube_api_key.txt` do disco a cada quadro renderizado enquanto o modal de chave YouTube está aberto, mantendo leituras frequentes do segredo em memória desnecessariamente.

#### Plano de Correção
1. Substituir `create_temp_work_dir` por `tempfile::Builder::new().prefix("vidkatalog_").tempdir()` (permissões `0o700` atômicas; `tempfile` já está presente no `Cargo.lock`).
2. Impor limite de tamanho (ex.: `512 KB`) ao ler JSONs em `load_packs_from_dir` e não carregar `./locales` de CWD arbitrário em builds de release (ou priorizar diretório do executável e `user_locales_dir()`).
3. Restringir carregamento de `.env` ao diretório de dados do app (`~/.local/share/vidkatalog/.env`) ou apenas em modo dev (`cfg!(debug_assertions)`).
4. Em `app.rs:2395`, reutilizar `self.has_youtube_api_key` em vez de chamar `load_saved_youtube_api_key()`.

---

### [INFORMATIVA] SEC-11 — Controles Verificados e Pontos Fortes de Segurança

Os seguintes vetores do escopo foram auditados e testados com resultados **satisfatórios**:
1. **SQL Injection (`yt_db`):** Todas as queries em `video_repository.rs`, `folder_repository.rs`, `ai_key_repository.rs`, `channel_repository.rs`, `chat_repository.rs` e `transcript_repository.rs` utilizam exclusivamente parâmetros vinculados (`?1`, `?2`, ...). A busca `LIKE` escapa corretamente `\`, `%` e `_` com `ESCAPE '\'`. Comprovado pela suíte de testes `sql_injection_payloads_are_neutralized_across_all_repositories`.
2. **Path Traversal no `ThumbnailCache`:** `validate_video_id` rejeita qualquer entrada fora de 11 caracteres ASCII `[A-Za-z0-9_-]`, bloqueando `../`, barras, bytes nulos e extensões maliciosas. Comprovado em `thumbnail_cache_blocks_path_traversal_and_null_bytes_in_video_id`.
3. **Memory Safety (`unsafe` / `.unwrap()`):** Zero blocos `unsafe` no workspace; apenas 2 `.expect()` em produção (`crates/yt_core/src/i18n.rs:63, 65`) sobre arquivos embutidos em tempo de compilação (`include_str!`).
4. **Higiene de Segredos no Git e Exportação:** `.env` e `client_secret_*.json` constam no `.gitignore` e nunca foram commitados no repositório (`git log --all -- .env client_secret_*.json` vazio). `Database::export_library()` não exporta `ai_api_keys` nem `YOUTUBE_API_KEY`.
5. **Higienização do `Cargo.lock`:** Recomenda-se usar `sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio", "sqlite", "migrate"] }` para reduzir superfície de dependências transitivas não utilizadas (como `sqlx-mysql`/`rsa`).

---

## 5. Suíte de Testes de Regressão de Segurança (Branch `security/audit-fixes`)

Os testes exploratórios iniciais foram convertidos em **15 testes permanentes de regressão de segurança** distribuídos pelos 3 crates (total de **104/104 testes passando**, `cargo clippy --all-targets` com 0 avisos, `cargo fmt --check` limpo):

- **`crates/yt_core/tests/security_audit.rs` (10 testes):**
  - `url_parser_rejects_injection_null_bytes_traversal_and_huge_inputs` — comprova rejeição de payloads de injeção, bytes nulos `\0`, traversal e strings de 128–256 KB.
  - `sec09_url_parser_rejects_non_http_schemes_and_userinfo` — garante rejeição de `javascript://`, `file://`, `ftp://` e `user:pass@host`.
  - `sec01_stream_resolver_rejects_argument_injection_and_non_youtube_urls` — garante rejeição de `--exec=...`, `-a`, `file://` e hosts não-YouTube antes de acionar `yt-dlp` ou GStreamer.
  - `thumbnail_cache_blocks_path_traversal_and_null_bytes_in_video_id` — comprova defesa contra Path Traversal no cache.
  - `sec03_thumbnail_cache_blocks_ssrf_to_loopback_and_untrusted_hosts` — garante bloqueio de SSRF (zero requisições recebidas pelo servidor loopback) e validação de allowlist HTTPS de CDNs do YouTube.
  - `sec04_youtube_and_gemini_api_keys_never_leak_in_http_errors_or_debug` — garante que `YOUTUBE_API_KEY` e chave Gemini não vazam em `CoreError::Http` nem em `Debug` (`[REDACTED]`).
  - `sec06_ai_base_url_and_model_validators_block_cleartext_and_path_injection` — garante bloqueio de `http://` remoto, `file://`, credenciais em URL e `../`/`?`/`#` em nomes de modelo.
  - `sec07_transcript_timestamp_overflow_never_panics` — garante que timestamps com overflow `u64` são descartados sem panic.
  - `parsers_handle_fuzz_inputs_without_panicking` — fuzzing manual (200 KB, `\0`, Unicode RTL, tags malformadas, durações ISO-8601 gigantes).
  - `downloader_and_subtitles_reject_traversal_video_ids` — comprova rejeição de `video_id` com traversal antes de criar diretórios.

- **`crates/yt_db/tests/security_audit.rs` (4 testes):**
  - `sql_injection_payloads_are_neutralized_across_all_repositories` — testa 8 payloads clássicos de SQLi em todos os repositórios.
  - `giant_strings_do_not_crash_sqlite_persistence_or_search` — testa persistência e busca com payloads de 128–256 KB e wildcards repetidos.
  - `sec01_sec02_sec06_sec09_db_rejects_malicious_ids_urls_thumbnails_and_ai_config` — garante rejeição na camada de persistência de IDs com traversal, `--exec=...`, `file://`, URLs SSRF, `http://` remoto em IA e modelos com `../`.
  - `sec05_sqlite_database_file_enforces_owner_only_permissions` — valida permissões `0700` no diretório e `0600` no arquivo SQLite em Unix.

- **`crates/yt_gui/src/app.rs` (`sec02_external_open_validators_block_dangerous_urls_and_paths`):**
  - Garante que `OpenInBrowser` só abre URLs canônicas do YouTube e que `OpenLocalPath` bloqueia esquemas URI, bytes nulos e scripts executáveis (`.sh`).

---

## 6. Resumo das Remediações Aplicadas

- [x] **Fase 1 (`SEC-01` a `SEC-05`):**
  - `SEC-01`: `stream_resolver.rs`, `video_downloader.rs`, `transcript_extractor.rs` e `youtube_client.rs` sempre utilizam URL canônica do YouTube e separador `--` antes de argumentos posicionais no `yt-dlp`.
  - `SEC-02`: `app.rs` valida estritamente URLs do YouTube em `OpenInBrowser` e caminhos/extensões locais em `OpenLocalPath`.
  - `SEC-03`: `thumbnail_cache.rs` valida allowlist HTTPS de CDNs do YouTube, aplica `redirect::Policy::custom` e limita downloads em streaming a `5 MB`.
  - `SEC-04`: `youtube_client.rs` e `ai_client.rs` enviam chaves Google via header `x-goog-api-key`, `CoreError::from(reqwest::Error)` usa `.without_url()`, e `YouTubeClient`/`AiApiKey`/`NewAiApiKey`/`UpdateAiApiKey`/`AiApiKeyRow` mascaram segredos em `Debug`.
  - `SEC-05`: Permissões `0o700`/`0o600` atômicas em `save_youtube_api_key`, `Database::connect_file` (incluindo `-wal`/`-shm`) e `migrate_legacy_data_between`. *(Nota: migração futura para `keyring` do SO continua recomendada como evolução de defesa em profundidade.)*
- [x] **Fase 2 (`SEC-06` a `SEC-08`):**
  - `SEC-06`: Validação de `base_url` (HTTPS remoto / HTTP loopback apenas), `model` e `file.name` (`files/[A-Za-z0-9_-]+`) em `ai_client.rs` e `ai_key_repository.rs`.
  - `SEC-07`: Aritmética `checked_mul`/`checked_add` em `parse_clock_to_secs`, checagem de stride/bounds segura no callback GStreamer e validação de esquema HTTP(S) em `VideoPlayer::start`.
  - `SEC-08`: `.github/workflows/release.yml` atualizado com `permissions` mínimas por job, gate `security-checks` (`fmt`, `clippy`, `test`, `cargo audit`), verificação SHA-256 para `yt-dlp` e instaladores `.msi` do GStreamer; `scripts/package-linux-appimage.sh` ajustado com prioridade de `PATH` segura e suporte a checksum SHA-256 opcional.
- [x] **Fase 3 (`SEC-09` a `SEC-11`):**
  - `SEC-09`: `extract_video_id` rejeita esquemas não-HTTP(S) e userinfo; `VideoRepository` e `ChannelRepository` validam IDs e URLs na persistência.
  - `SEC-10`: `create_temp_work_dir` usa criação atômica `0o700` sem `create_dir_all`, `i18n.rs` impõe limite de `512 KB` e restringe `./locales` do CWD a debug builds, `dotenvy::dotenv()` restrito a debug builds, e `app.rs` reutiliza `self.has_youtube_api_key` em `view()`.
  - `SEC-11`: `Cargo.toml` atualizado para `sqlx` com `default-features = false` mantendo apenas `runtime-tokio`, `sqlite`, `migrate` e `macros`.
