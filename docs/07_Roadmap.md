# 07. Execution Roadmap

## Fase 1: Setup e Persistência (`yt_db`)
- [x] Inicializar Cargo Workspace (`yt_gui`, `yt_core`, `yt_db`).
- [x] Configurar SQLite com `sqlx` e criar as tabelas `folders` e `videos`.
- [x] Implementar testes unitários para CRUD de pastas e vídeos.

## Fase 2: Integração YouTube (`yt_core`)
- [x] Implementar parser de URLs do YouTube (extração de `video_id`).
- [x] Implementar busca via YouTube Data API v3 e fallback via oEmbed.
- [x] Implementar download e cache local de thumbnails.

## Fase 3: Interface Gráfica Base (`yt_gui`)
- [ ] Implementar layout principal com Sidebar de pastas e área de conteúdo seguindo `docs/06_Design_System.md`.
- [ ] Conectar criação/exclusão de pastas no menu lateral.
- [ ] Exibir lista de vídeos salvos e filtro de Favoritos.

## Fase 4: Busca Integrada e Polimento
- [ ] Implementar aba/modo de busca no YouTube dentro do app com botão "Salvar na Pasta".
- [ ] Adicionar modal para colar URL direta e editar anotações do vídeo.
- [ ] Adicionar suporte a abertura externa no navegador padrão (`open::that`).