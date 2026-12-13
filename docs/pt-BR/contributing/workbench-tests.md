# Testes da bancada

A maioria das regressões da mudança para o Vitral não estava dentro de um componente: estava onde as peças se encontram. A roda do mouse rolava o editor em vez da lista sob o ponteiro, uma visão usava um tamanho fixo de 1280×720 em vez do tamanho da janela, um clique perto do fim do editor era tomado como clique na barra de status. Testes de um componente ao lado de um substituto do editor não enxergam isso. Os testes da bancada rodam a janela inteira do Graphite.

## A bancada de testes

`app/workbench_harness.rs` (só em builds de teste) fornece `Workbench`: a janela do Graphite rodando num teste, sem janela na tela nem GPU.

- **A mesma janela do editor.** A bancada monta o conteúdo da janela com `build_window_content`, de `app/vitral_host.rs`, a função que o editor em execução usa: a superfície do Graphite com todos os tratadores de ponteiro, roda, tecla, texto e arquivos soltos, dentro da interface nativa completa. Só o pintor muda.
- **O mesmo loop.** Cada frame entrega os eventos que as threads de fundo enviaram, executa `idle_step` (os comandos que a interface enfileirou, o trabalho de fundo e a sincronização da interface, como faz `about_to_wait`), desenha um frame e executa `idle_step` de novo.
- **O mesmo código de frame.** `WorkbenchPainter::draw_frame` define a escala, o tamanho da fonte, as métricas da superfície e o tema, e então chama `draw_into_renderer`, exatamente como na GPU. A bancada passa um renderizador de gravação em vez de um de GPU.
- **Entrada real.** Cliques, arrastos, a roda, atalhos e digitação passam pela bancada de testes do Vitral, então caem no elemento que estiver naquele ponto da janela, interface ou superfície, como sob um ponteiro real.

```rust
let mut workbench = Workbench::new();               // 1200×760 em escala 1, pequeno workspace Rust
workbench.open("notes.txt");
workbench.click_drawn_text("first line", 0);        // clica onde o texto foi desenhado
workbench.type_text("zz");
assert!(workbench.surface_shows("zzfirst line"));
```

`Workbench::options()` define o tamanho da janela, a escala da tela e arquivos extras do workspace. `resize` e `set_scale` os mudam durante um teste. O workspace fica numa pasta temporária e o app usa um perfil isolado, então os testes nunca leem nem gravam configurações pessoais.

### O que dá para verificar

| Pergunta | Auxiliar |
|---|---|
| O que a superfície desenhou, e onde | `drawn`, `drawn_texts`, `surface_shows`, `drawn_text_at` |
| O que a interface nativa mostra | `chrome_shows`, `names(Role)` e a bancada do Vitral em `ui` |
| O estado do app | `app` (o `App`), `chrome` (os sinais da interface), `active_path`, `active_text` |
| A posição e o tamanho da superfície | `surface_rect`, `surface_point`, `metrics` |

As coordenadas são pixels lógicos da janela, a não ser que o nome diga físicos. Os pixels físicos da superfície são os lógicos vezes a escala, como numa tela de alta densidade.

## O renderizador de gravação

`graphite_render::Renderer::recording(width, height, font_size)` cria um renderizador sem GPU. Ele recebe as mesmas chamadas de desenho do renderizador de GPU, mas guarda o que pediram para desenhar: `take_recording` devolve os retângulos, as linhas de texto, os ícones e as imagens do frame, com translações e recortes já aplicados, na ordem do desenho. Ele não carrega fontes do sistema nem molda texto. A célula monoespaçada tem seis décimos do tamanho da fonte, então os layouts são iguais em qualquer máquina.

## Suítes

Os testes da bancada ficam em `app/workbench_tests/`, um módulo por assunto.

| Módulo | O que protege |
|---|---|
| `regressions` | Um teste para cada regressão da mudança para o Vitral que a 0.2.0 corrigiu, com o nome da entrada do changelog: a roda com quebra de linha, tela cheia, setas nos seletores, os botões do Workspace Trust, a seta de redimensionar, texto composto com um método de entrada, a borda do painel, Page Down no Explorer, a roda sobre o Explorer e sobre seletores, F10, um clique fechando um seletor, um clique na última linha do editor, Customize Layout, e grupos de editor e cursores em qualquer tamanho de janela. |
| `layout` | Invariantes da geometria da janela em quatro tamanhos e quatro fatores de escala: a superfície preenche o espaço entre a barra de título e a barra de status e ocupa o espaço da barra de status quando ela some, as partes da superfície nunca se sobrepõem e desenham dentro dela, seletores, menus e diálogos ficam dentro da janela, a menor janela na maior escala ainda mostra o editor, e os controles da barra de título nunca se sobrepõem. |
| `snapshots` | O que a janela mostra em dez estados (ao abrir, com um arquivo aberto, a paleta de comandos, o menu Arquivo, o menu de contexto do Explorer, Localizar, o painel de problemas com dois grupos de editores, configurações, o tema claro e a janela em português) é comparado com um arquivo de texto em `workbench_tests/snapshots/`: todo texto que a superfície desenha, com posição e cor, todo texto do chrome, com sua caixa, e o papel e o nome de cada nó que os leitores de tela recebem. Veja [snapshots](#snapshots). |
| `themes` | Todos os temas embutidos (as duas paletas embutidas, todos os temas visuais embutidos, os temas de cores que vêm com o Graphite e o alto contraste): todo texto que a superfície e o chrome desenham mantém contraste de pelo menos 3:1 com o que está embaixo dele, também com a paleta de comandos e um menu de contexto abertos; uma paleta clara dá menus e seletores claros, e uma escura, escuros; trocar de tema recolore a barra lateral na hora; e o tema de um teste nunca chega a outro. |
| `accessibility` | O que leitores de tela e quem usa o teclado recebem, em catorze estados da janela (seletores, menus, visões da barra lateral, o painel, configurações e diálogos): tudo em que o usuário pode agir tem nome, um papel que diz que age e pode ser alcançado pelo teclado; os botões da barra de título e da barra de status têm nome, Enter e Espaço os pressionam, o Tab passa por eles, e um clique neles deixa as teclas com o editor. |
| `commands` | Todos os comandos registrados, menos os que sairiam do teste (sair, novas janelas, o navegador, a rede, shells, tarefas, depuradores e kernels), rodam uma vez numa janela nova e outra depois de todos os outros na mesma janela: nenhum entra em pânico e a janela continua desenhando. |
| `keybindings` | Cada atalho padrão é pressionado na janela, e o comando que o mapa de teclas dá para ele naquele estado precisa rodar, para nenhuma parte da janela tomar teclas que deveria repassar. |
| `i18n` | A janela iniciada em português, em vinte e três estados (menus, seletores, menus de contexto, visões da barra lateral, painéis, Localizar, Configurações e os atalhos de teclado): nenhum texto que ela desenha ou entrega a leitores de tela é o inglês de uma chave que o português traduz de outro jeito, e a barra de menus mostra português. Veja [localização](../features/localization.md#verificação). |
| `performance` | Limites que rodam em toda execução dos testes. Sem relógio: o que um quadro desenha, os textos do chrome e os nós de acessibilidade são os mesmos para um arquivo de 1.000 linhas e um de 100.000, no início e no meio dele, e o Explorer de 3.000 arquivos monta só as linhas visíveis. Com relógio, com margens largas: uma tecla ou um giro da roda no arquivo grande leva no máximo 40 vezes o que leva no pequeno, então um trabalho que cresce mais rápido que o documento falha; uma janela nova, abrir o arquivo grande e o Quick Open sobre 3.000 arquivos ficam dentro de limites bem acima dos tempos usuais. |
| `fuzz` | Longas sequências de ações aleatórias numa janela (texto digitado, teclas, atalhos padrão, comandos, cliques, arrastos e giros da roda no editor, redimensionamentos e arquivos abertos), escolhidas por um gerador com semente para que cada sequência sempre se repita: depois de cada ação a janela continua desenhando, nada fica emprestado e o cursor fica dentro do documento. Um segundo teste faz edições aleatórias, desfaz todas para recuperar o arquivo e refaz todas para recuperar as edições. Uma falha diz a semente, o passo e as últimas ações. |

Algumas correções são protegidas em outro lugar, no nível em que podem ser alcançadas: a verificação de JSON schema só em arquivos JSON (`schema_tests`), o leitor de erros do servidor de linguagem (`stderr_tests`), o menu Run lendo o `launch.json` (`vitral_chrome::menus`) e a recuperação de rascunhos após uma falha (`draft_recovery`, com processos reais). Redimensionar a janela pelas bordas é feito pela camada de plataforma do Vitral, fora do conteúdo da janela; o seletor de **Install from VSIX** é um diálogo do sistema; e as páginas web precisam do web view do sistema. Esses continuam na [lista de verificação manual](manual-verification.md).

Os testes de redimensionamento da barra lateral primária arrastam o divisor para dentro do Explorer e verificam que soltar o botão do mouse ou cancelar o arraste encerra o redimensionamento.

## Executando

```sh
cargo test -p graphite-app --bin graphite workbench_
```

Os testes da bancada são testes unitários comuns: `cargo test --workspace` e `graphite-xtask verify` os executam. Cada um leva milissegundos e não precisa de GPU, rede nem servidor de linguagem instalado.

## Sequências aleatórias mais longas

Cada semente do `fuzz` executa 300 ações. Para procurar falhas mais raras à mão, defina `GRAPHITE_FUZZ_STEPS` para sequências mais longas e `GRAPHITE_FUZZ_SEED` para somar um número a cada semente, o que gera outras sequências:

```sh
GRAPHITE_FUZZ_STEPS=15000 GRAPHITE_FUZZ_SEED=1000 cargo test -p graphite-app --bin graphite workbench_tests::fuzz
```

Uma falha diz a semente; as mesmas variáveis a repetem. As sequências pulam o que `commands` pula, além da paleta de comandos, dos menus e do Ctrl+Shift+N, onde uma tecla perdida poderia iniciar outro programa, e só clicam no texto do editor.

## Snapshots

Um teste de snapshot falha com qualquer mudança no que a janela mostra e imprime as primeiras linhas diferentes. Quando a mudança é intencional, grave os arquivos de novo e revise-os no diff antes do commit:

```sh
GRAPHITE_UPDATE_SNAPSHOTS=1 cargo test -p graphite-app --bin graphite workbench_tests::snapshots
```

Os arquivos são iguais em toda máquina: o chrome mede o texto com as fontes que o Graphite traz e o renderizador de gravação da superfície com uma célula fixa, os workspaces de teste têm nomes do mesmo tamanho, o nome do workspace vira `<workspace>`, os caminhos usam `/`, e a mensagem de status, que traz o caminho completo de um arquivo aberto, é limpa antes. `the_same_window_gives_the_same_snapshot` verifica que duas janelas idênticas dão o mesmo arquivo.

## Temas em testes paralelos

No editor, o tema ativo (as chaves de escuro e de alto contraste, as cores do tema e o tema visual) é compartilhado por todo o processo. Os testes rodam em threads paralelas, então nos testes cada thread guarda sua própria cópia: um teste que escolhe um tema nunca muda as cores de outro. As cores do chrome leem a escolha de tema da janela, então todas as partes dele são redesenhadas quando o tema muda.

## Diálogos e a área de transferência nos testes

Nos testes, os diálogos de arquivo do sistema nunca abrem: `app::file_dialog` registra cada pedido na thread que o fez e responde como se a pessoa tivesse cancelado, e `take_requests` os lista. A área de transferência do sistema é uma área em memória, uma por thread, então os testes nunca leem nem substituem o que a pessoa que os roda copiou. `command_execution::take_executed` lista os comandos que uma thread pediu para rodar.

## Limites

O renderizador de gravação não desenha pixels, então não pega um defeito de shader ou de GPU; os testes do próprio renderizador de GPU em `graphite-render` cobrem isso onde há GPU. Páginas web e diálogos do sistema não aparecem nos testes. As verificações manuais continuam na [lista de verificação manual](manual-verification.md).
