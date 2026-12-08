## Novas funcionalidades

- Temas visuais definem todo o visual da área de trabalho: cores, fonte da interface, cantos, sombras e tamanhos dos menus. O **Graphite Simple** é o tema visual padrão e é travado para nunca mudar; outros visuais são temas novos. Os temas visuais aparecem primeiro em **Temas**.
- Instale temas visuais de fora do Graphite como arquivos JSON na pasta `visual-themes` do perfil. Eles não podem substituir um tema embutido, e arquivos inválidos são informados no log de erros.
- A paleta de comandos, o Quick Open e os outros seletores (Ir para Linha, Ir para Símbolo, caixas de entrada) agora usam uma caixa de texto nativa: selecione texto com o mouse ou o teclado, copie, cole, desfaça e digite com um editor de método de entrada, depois escolha um resultado com as setas, a roda do mouse, Enter ou um clique.
- Os menus do Explorer, da visão de Extensões, do Controle de Código-Fonte (grafo de commits, arquivos alterados, botão de commit e menu **…**) e da barra do terminal agora são menus nativos: abrem com o teclado na primeira linha, andam com as setas ou digitando, abrem submenus com a seta para a direita ou o ponteiro e fecham com Escape ou um clique fora.

## Melhorias

- O Graphite Simple não é mais um tema de cores separado: o nome agora seleciona o tema visual embutido, e o arquivo antigo do tema de cores é removido do perfil. Com a paleta escura e nenhum tema selecionado, o Graphite Simple fica ativo e `workbench.colorCustomizations` não altera mais as cores dele.

## Correções

- Menus desenhados com a paleta clara agora usam cores claras em vez de escuras.
- Temas de cores escuros que definem a cor do texto do editor, como o **Graphite Classic Dark**, não deixam mais o fundo do editor claro. As cores de um tema agora substituem cada papel só na paleta a que pertencem.
- Com a paleta de comandos ou um seletor de símbolos aberto, as setas movem a seleção da lista em vez de mover o cursor do editor atrás dela.
