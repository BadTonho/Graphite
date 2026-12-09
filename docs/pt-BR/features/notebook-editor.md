# Editor de notebook

Arquivos terminados em `.ipynb` (notebooks Jupyter de formato 4) abrem como notebook: uma lista vertical de células, cada uma com seu próprio editor. Um arquivo que não é um notebook válido abre como texto comum.

## O que é preservado

Tudo o que está no arquivo é mantido ao salvar, inclusive campos que este programa não entende (no notebook, nos metadados, nas células e nas saídas). O arquivo é escrito como o Jupyter escreve: chaves em ordem, indentação de um espaço, o código dividido em linhas, quebra de linha no fim. Um notebook formatado de outro jeito aparece como não modificado ao abrir e só é reescrito nesse formato quando você salva. A partir do formato 4.5 toda célula tem um id único; células sem id ganham um.

## Células

Cada célula mostra um cabeçalho (`[3]` para uma célula de código que rodou como a terceira execução, `[ ]` para uma que não rodou, `markdown` ou `raw`), sua entrada e, nas células de código, as saídas como texto (fluxo, resultados e erros, sem as cores do terminal). A célula com o foco tem uma barra à esquerda: azul no modo de comando, verde durante a edição. As células selecionadas têm o fundo colorido.

Há dois modos, como no Jupyter.

### Modo de comando (as teclas agem sobre células)

| Tecla | Comando |
| --- | --- |
| Enter | Editar a célula. |
| Cima / Baixo, `K` / `J` | Focar a célula anterior ou a próxima. Com Shift a seleção se estende a várias células. |
| Home / End | Primeira ou última célula. |
| `A` / `B` | Inserir uma célula de código acima ou abaixo e editá-la. |
| `D` `D` | Excluir as células selecionadas (aperte `D` duas vezes). Excluir todas deixa uma célula de código vazia. |
| `M` / `Y` / `R` | Mudar a célula para markdown, código ou raw. Sair do tipo código descarta as saídas e a contagem de execução. |
| Shift+`M` | Juntar as células selecionadas, ou a célula com a próxima. |
| Ctrl+Shift+Baixo | Mover as células selecionadas para baixo (e o comando equivalente para cima). |
| `X` / `C` / `V` | Recortar, copiar e colar células. As células coladas ganham ids novos. |
| `O` | Recolher ou expandir as saídas. |
| `H` | Recolher ou expandir a entrada. |
| `L` | Mostrar ou ocultar os números de linha. |
| Ctrl+`A` | Selecionar todas as células. |

### Modo de edição (as teclas editam o texto da célula)

Digitar, Enter, Tab (insere espaços), Backspace, Delete, as setas, Home e End (com Shift para selecionar), Ctrl+`A` (selecionar o texto da célula), Ctrl+`C`, Ctrl+`X` e Ctrl+`V` funcionam como no editor de texto. Cima na primeira linha e Baixo na última passam para a célula vizinha na mesma coluna. Escape volta ao modo de comando. Shift+Enter ou Ctrl+Enter saem da célula e focam a próxima. Ctrl+Shift+`-` divide a célula no cursor. Um clique na entrada de uma célula começa a edição naquele ponto; um clique em outro lugar da célula a seleciona.

## Desfazer

Ctrl+`Z` e Ctrl+`Y` (ou Ctrl+Shift+`Z`) desfazem e refazem nos dois modos, em um único histórico para o texto digitado em qualquer célula e para as operações com células (inserir, excluir, mover, dividir, juntar, mudar de tipo). Desfazer até o estado salvo deixa o documento sem modificações.

## Salvar e recarregar

O notebook é um documento comum: aparece como modificado na aba, salva com os comandos de sempre e é recarregado quando o arquivo muda no disco e não tem edições não salvas.

Todos os comandos também estão na paleta de comandos, na categoria **Notebook**.

## Executando células

Uma faixa acima das células mostra o kernel do notebook e o que ele está fazendo (não iniciado, iniciando, ocioso, ocupado, parado). As células de código rodam em um kernel Jupyter que este programa inicia como um processo local e com o qual fala pelo protocolo Jupyter; nada precisa estar rodando antes, mas é preciso ter um kernel instalado (para Python, o `ipykernel`).

**Escolhendo o kernel.** Na primeira execução usa-se o kernel que o notebook pede nos metadados. Se ele não nomear um que esteja instalado, usa-se o único kernel da linguagem, ou o único que existe. Quando a escolha é sua, abre-se o seletor de kernel e nada é executado. **Selecionar kernel do notebook** abre o seletor a qualquer momento. A escolha é gravada nos metadados do notebook, como o Jupyter faz, então o notebook aparece como modificado. Os kernels são procurados nos diretórios de kernelspec do Jupyter (`JUPYTER_PATH`, o diretório do usuário e os do sistema) e ao lado dos programas Python do `PATH`; se nenhum estiver registrado, oferece-se o primeiro Python do `PATH`.

| Comando | Tecla | O que faz |
| --- | --- | --- |
| Executar célula | Ctrl+Enter | Executa as células selecionadas. |
| Executar célula e selecionar a de baixo | Shift+Enter | Executa e vai para a próxima célula; depois da última, cria uma nova. |
| Executar célula e inserir abaixo | Alt+Enter | Executa, cria uma célula abaixo e a edita. |
| Executar todas as células | | Executa todas as células de código em ordem. |
| Executar as células acima / a célula e todas abaixo | | Executa as células antes da seleção / a seleção e tudo que vem depois. |
| Interromper o kernel | | Para o que está rodando. |
| Reiniciar o kernel | | Encerra o kernel e o inicia de novo; as células em execução param. |
| Reiniciar o kernel e executar todas as células | | O mesmo, e depois executa tudo. |
| Encerrar o kernel | | Pede ao kernel que saia; a próxima execução inicia um novo. |
| Limpar as saídas da célula / todas as saídas | | Remove saídas e contagens de execução. |

As células são enviadas ao kernel em ordem, e ele as executa uma após a outra. Uma célula mostra `[*]` do envio até terminar, e depois a contagem de execução. As saídas antigas são trocadas quando a execução dela começa. Fluxos, resultados, erros, `clear_output` e exibições atualizáveis (`update_display_data`) são aplicados conforme o kernel informa. Saídas e contagens fazem parte do notebook, então são salvas com ele. Se uma célula falha, o kernel pula as células que estavam na fila atrás dela. Células vazias e células markdown não são enviadas. Editar uma célula que está esperando não muda o que foi enviado.

A interrupção usa o evento de interrupção do kernel no Windows e SIGINT nos outros sistemas. No Windows, o Python só percebe a interrupção quando uma chamada como `time.sleep` retorna.

Se o kernel terminar sozinho, a faixa avisa que parou e a próxima execução inicia um novo. Fechar o notebook encerra o kernel dele. Se o arquivo for recarregado do disco com células em execução, as execuções em andamento são descartadas e o kernel é mantido.


## Saídas

Cada saída é desenhada sob a sua célula, na ordem em que o kernel a produziu.

| Saída | Como aparece |
| --- | --- |
| Fluxos de texto (`stdout`, `stderr`) | Como texto; pedaços do mesmo fluxo são juntados, e um retorno de carro reescreve a linha (barras de progresso). |
| Erros | O traceback, sem as cores do terminal. |
| Imagens (`image/png`, `image/jpeg`, `image/svg+xml`) | Como imagem, reduzida para caber numa caixa de 900 x 480 sem ampliar. Um tamanho nos metadados da saída é usado quando existe. Desenhos SVG são desenhados com o dobro do tamanho em que aparecem, com as fontes do sistema para o texto deles. |
| HTML (`text/html`) | Como uma página na caixa que o texto dela ocupa: tabelas, texto formatado e imagens embutidas aparecem como no navegador, nas cores e na altura de linha do editor. A página não executa scripts e não carrega nada de fora; links abrem no navegador do sistema. Onde páginas não podem ser exibidas, e até a página aparecer, o HTML é lido como texto (tags removidas, listas com marcadores, tabelas alinhadas em colunas). HTML sem texto, como um script que desenha um gráfico, e HTML acima de 2 MB são mostrados pelo texto simples. |
| Resultados e exibições com outros dados | O primeiro destes que existir: o texto simples; o código Markdown ou LaTeX; JSON formatado. |
| Qualquer outra coisa | Uma linha com os tipos de dados que não foram mostrados. |

Limites impedem que uma saída descontrolada trave a janela: no máximo 5000 linhas por célula, 10000 caracteres por linha, uma imagem de no máximo 25 MB em base64 e 40 milhões de pixels, e as imagens são reduzidas para no máximo 2000 pixels de lado para o desenho. A saída que passa de um limite é cortada e diz quanto ficou de fora; uma imagem acima do limite é trocada por uma linha dizendo o motivo. O arquivo do notebook não é cortado: tudo o que o kernel enviou é salvo.

As imagens são desenhadas pelo atlas de imagens do renderizador. O desenho precisa de uma janela, então não foi conferido visualmente; a decodificação, a redução, o dimensionamento e o layout são testados.

As páginas HTML (`app/notebooks/notebook_pages.rs`) são abertas só para as saídas na tela, no máximo 12 por vez; uma página que sai da área visível é ocultada e as que estão há mais tempo sem aparecer são fechadas. Quando uma saída está parcialmente fora da área visível, a página cobre a parte que aparece e sobe o conteúdo pela parte oculta, então fica alinhada com o notebook. As páginas passam pelo mesmo `WebviewHost` das outras páginas web (veja [o framework de UI](../architecture/ui-framework.md)); no Wayland o texto continua no lugar delas.

As saídas podem ser recolhidas (uma linha avisa) e limpas como qualquer outra saída. Uma célula executada de novo troca as saídas quando a execução começa.

## Seções, busca e estrutura

Uma **seção** é uma célula markdown que começa com um título (`#` a `######` e um espaço) e as células depois dela, até o próximo título do mesmo nível ou de nível mais alto.

| Comando | O que faz |
| --- | --- |
| Recolher / expandir a seção, Recolher / expandir seção | Oculta as células sob o título em que o foco está (ou as mostra de novo). Um título recolhido diz quantas células oculta. Cima e Baixo pulam as células ocultas. |
| Recolher todas as seções / Expandir todas as seções | Faz isso com todos os títulos. |
| Executar as células da seção / Executar só a célula | Executa as células de código da seção da célula em foco / só a célula em foco. |
| Alternar a rolagem fixa | Mantém o título da seção que está sendo lida fixo no topo depois que a célula dele saiu da tela. |
| Buscar no notebook | Uma lista das linhas de todas as células que se reduz conforme você digita; escolher uma vai até ela, com o resultado selecionado. |
| Buscar o próximo / o anterior, Ocultar a busca | Vai ao próximo ou ao anterior resultado da última busca, entre células e dando a volta no notebook, abrindo as seções recolhidas que o escondem. |
| Definir o perfil do kernel | O mesmo que Selecionar kernel do notebook. |

Recolher, rolagem fixa e números de linha são configurações de visualização: não modificam o arquivo.

A visão de estrutura de um notebook lista os títulos das células markdown como uma árvore, com as células de código (e, se pedido, as funções e classes que declaram) sob o título que as precede. Clicar numa entrada vai até a célula e abre a seção recolhida que a escondia. **Estrutura: mostrar células de código**, **mostrar símbolos das células de código** e **mostrar só os títulos markdown** mudam o que é listado.

Os kernels fornecidos por extensões (controladores de notebook) aparecem junto com os kernels Jupyter instalados em **Selecionar kernel do notebook**, e os notebooks em um formato que uma extensão define também abrem neste editor. Veja [API de extensões](extension-api.md).
