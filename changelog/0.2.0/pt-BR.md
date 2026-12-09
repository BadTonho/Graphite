## Novas funcionalidades

- Temas visuais definem todo o visual da área de trabalho: cores, fonte da interface, cantos, sombras e tamanhos dos menus. O **Graphite Simple** é o tema visual padrão e é travado para nunca mudar; outros visuais são temas novos. Os temas visuais aparecem primeiro em **Temas**.
- Instale temas visuais de fora do Graphite como arquivos JSON na pasta `visual-themes` do perfil. Eles não podem substituir um tema embutido, e arquivos inválidos são informados no log de erros.
- A paleta de comandos, o Quick Open e os outros seletores (Ir para Linha, Ir para Símbolo, caixas de entrada) agora usam uma caixa de texto nativa: selecione texto com o mouse ou o teclado, copie, cole, desfaça e digite com um editor de método de entrada, depois escolha um resultado com as setas, a roda do mouse, Enter ou um clique.
- Os menus do Explorer, da visão de Extensões, do Controle de Código-Fonte (grafo de commits, arquivos alterados, botão de commit e menu **…**) e da barra do terminal agora são menus nativos: abrem com o teclado na primeira linha, andam com as setas ou digitando, abrem submenus com a seta para a direita ou o ponteiro e fecham com Escape ou um clique fora.
- Diálogos e caixas de entrada agora são nativos: confirmações (excluir, descartar, publicar, alterações não salvas), caixas de nome (novo arquivo, renomear, branch, condição de breakpoint), o código de login do GitHub e todas as páginas de Ajuda. As caixas de entrada são campos de texto de verdade, com seleção, área de transferência, desfazer e editor de método de entrada, os botões recebem foco do teclado, e Escape e Enter continuam funcionando como antes.
- A notificação de erro e o banner de Confiança do Workspace agora são nativos, com botões que funcionam pelo teclado e são anunciados por leitores de tela.
- As caixas de hover agora são nativas: o hover do servidor de linguagem e do depurador sob o cursor, os rótulos dos botões do Controle de Código-Fonte e o cartão de commit do Grafo, cujos links **[copy]** e do GitHub são botões de verdade. Caixas que só mostram informação deixam os cliques passarem para o editor embaixo.
- Temas visuais podem fazer menus, diálogos e outras camadas esmaecerem e deslizarem ao aparecer com a nova configuração `motion`. O Graphite Simple as mantém instantâneas, e as camadas sempre aparecem na hora quando o sistema pede menos movimento.
- O Explorador e a Estrutura agora são views nativas: as linhas mantêm os tamanhos e ícones de arquivo do Graphite (incluindo glifos de fontes de temas de ícones), leitores de tela as anunciam como árvores com o nível e o estado expandido de cada linha, e o nome de um arquivo novo ou renomeado é digitado em um campo de texto real, com seleção, área de transferência e desfazer. Cliques, arrastar e soltar entre pastas, a roda do mouse, o teclado e o menu do botão direito funcionam como antes.
- O Controle de Código-Fonte agora é uma view nativa: botões, seções, arquivos e commits do Grafo são alcançados com Tab, acionados com Enter ou Espaço e anunciados por leitores de tela, e a mensagem de commit é um campo de texto real, com seleção, área de transferência, desfazer e suporte a métodos de entrada (Ctrl+Enter faz o commit, as setas percorrem o histórico de mensagens).
- A barra de localizar, a pesquisa no projeto, o cabeçalho do painel inferior com as listas de Problemas e Saída, a visualização de Extensões e o Test Explorer agora são nativos. Localizar, Substituir, a pesquisa no projeto com os filtros de inclusão e exclusão e a pesquisa de Extensões são campos de texto reais, com seleção, área de transferência, desfazer e suporte a métodos de entrada; as opções de pesquisa são caixas de seleção; resultados, problemas, extensões e testes são linhas que abrem com um clique ou com Enter; e as abas e os botões da barra de ferramentas do painel são alcançáveis com Tab e anunciados por leitores de tela. O terminal continua como antes.

## Melhorias

- O Graphite Simple não é mais um tema de cores separado: o nome agora seleciona o tema visual embutido, e o arquivo antigo do tema de cores é removido do perfil. Com a paleta escura e nenhum tema selecionado, o Graphite Simple fica ativo e `workbench.colorCustomizations` não altera mais as cores dele.
- Os itens da Barra de Atividades podem ser alcançados com Tab e abertos com Enter ou Espaço, Shift+F10 abre o menu da barra pelo teclado, e leitores de tela anunciam a barra como uma lista de abas, a visão ativa como selecionada e os botões de configurações e de perfil pelo nome.
- O seletor de branches do Controle de Código-Fonte (checkout, merge, rebase, excluir) agora abre na mesma caixa de entrada rápida da paleta de comandos, com seleção pelo mouse, pela roda e pelo teclado.

## Correções

- Menus desenhados com a paleta clara agora usam cores claras em vez de escuras.
- Temas de cores escuros que definem a cor do texto do editor, como o **Graphite Classic Dark**, não deixam mais o fundo do editor claro. As cores de um tema agora substituem cada papel só na paleta a que pertencem.
- Com a paleta de comandos ou um seletor de símbolos aberto, as setas movem a seleção da lista em vez de mover o cursor do editor atrás dela.
- No modo IA com o chrome nativo, os menus e diálogos antigos da barra de título não são mais desenhados uma segunda vez sob os nativos.
- Os botões do banner de Confiança do Workspace voltaram a funcionar com o chrome nativo.
- Com o chrome nativo, o ponteiro vira uma seta de redimensionar sobre as bordas das barras laterais, do painel e do Grafo do Controle de Código-Fonte, e continua assim enquanto arrasta.
- Com o chrome nativo, arrastar a borda do painel ou do Grafo do Controle de Código-Fonte volta a redimensioná-los, e o terminal acompanha o tamanho do painel.
- Com o chrome nativo, Page Up e Page Down no Explorador avançam pelas linhas que realmente cabem na barra lateral.
- Com o chrome nativo, os cliques na visualização de Extensões e nas páginas de detalhes das extensões voltam a funcionar, o seletor de arquivo de **Instalar a partir de VSIX** abre, e os menus da barra de ferramentas do terminal ficam dentro da janela.
