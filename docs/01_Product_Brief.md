# 01. Product Brief

## Visão Geral
Aplicação desktop nativa e local para buscar vídeos no YouTube, gerenciar uma biblioteca pessoal offline/local de links, marcar favoritos e organizar vídeos em uma estrutura hierárquica de pastas visíveis em um menu lateral.

## Proposta de Valor
- **Privacidade e Controle Local:** Todo o catálogo, tags, anotações e estrutura de pastas ficam armazenados localmente (SQLite), sem depender de playlists na nuvem do Google.
- **Organização Rápida:** Navegação instantânea por pastas no menu lateral, filtragem por favoritos e busca local instantânea.
- **Acesso Direto ao YouTube:** Busca integrada de vídeos e canais via YouTube Data API v3 (ou extração de metadados via URL/oEmbed) com abertura rápida no player externo ou navegador padrão.

## Funcionalidades Principais (MVP)
1. **Busca e Importação:** Pesquisar vídeos do YouTube diretamente no app ou colar uma URL para extrair título, canal, thumbnail e duração.
2. **Gestão de Pastas (Menu Lateral):** Criar, renomear, excluir e aninhar pastas (árvore de diretórios) exibidas de forma fixa na barra lateral esquerda.
3. **Favoritos e Links Salvos:** Salvar vídeos em pastas específicas, marcar/desmarcar como favorito (estrela) e adicionar notas pessoais ao link.
4. **Visualização e Abertura:** Exibir vídeos em grade (cards com thumbnail) ou lista compacta, com botão para abrir no navegador/player local.