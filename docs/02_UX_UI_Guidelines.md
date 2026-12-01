# 02. UX & UI Guidelines

## Layout Principal (3 Áreas)
1. **Sidebar Esquerda (Navegação & Pastas):**
   - Filtros fixos no topo: `Todos os Vídeos`, `Favoritos`, `Sem Pasta`.
   - Árvore de pastas customizadas com contador de itens por pasta e botão `+ Nova Pasta`.
2. **Barra Superior (Header / Busca):**
   - Campo de busca híbrido: alterna entre **Busca Local** (filtra biblioteca salva) e **Buscar no YouTube** (consulta API externa).
   - Botão de ação rápida `+ Adicionar URL` para colar links diretamente.
3. **Área Central (Workspace):**
   - Exibição dos cards de vídeo da pasta selecionada.
   - Ações rápidas no hover/card: Favoritar, Mover para Pasta, Copiar Link, Abrir no YouTube e Excluir.

## Princípios de Interação
- **Feedback Imediato:** Operações locais (favoritar, mover de pasta) devem atualizar o estado da UI instantaneamente sem telas de carregamento.
- **Atalhos de Teclado:** `Ctrl+F` foca na busca, `Ctrl+N` abre modal para colar URL, `Delete` remove item selecionado.
- **Resiliência Offline:** Thumbnails salvas em cache local para que a biblioteca funcione mesmo sem conexão com a internet.