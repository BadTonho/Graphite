# Workspace do Framework de UI Vitral

A próxima camada de interface do Graphite (cantos arredondados, sombras, layout Flexbox/Grid, animações, acessibilidade e webviews) está sendo construída como o Vitral, um framework de UI Rust de uso geral. O Vitral fica em um repositório próprio e público, [BadTonho/vitral](https://github.com/BadTonho/vitral), incluído aqui como submódulo git em `framework/`.

As crates se chamam `vitral-*`. O nome só fica reservado no crates.io quando a primeira versão for publicada.

## Estrutura

```
Graphite/
├── Cargo.toml        Workspace do Graphite (exclui framework/)
├── .gitmodules       Aponta framework/ para o repositório do Vitral
├── crates/           Crates do Graphite
└── framework/        Submódulo git: o repositório do Vitral
    ├── Cargo.toml    Workspace próprio, Cargo.lock próprio
    ├── crates/       core, layout, render, animation, a11y, platform, workspace-checks
    ├── docs/en/  docs/pt-BR/
    ├── AGENTS.md  LICENSE-MIT  LICENSE-APACHE  README.md
```

- O `Cargo.toml` da raiz lista `framework` em `exclude`, então o framework nunca herda configurações, versões de dependências ou o lock file do workspace do Graphite.
- O Graphite vai depender das crates do framework por `path = "framework/crates/..."`. Quando o Vitral for publicado no crates.io, isso vira uma dependência por versão e o submódulo é removido.

## Trabalhando com o submódulo

Clone o Graphite com o submódulo, ou baixe-o em um clone existente:

```sh
git clone --recurse-submodules https://github.com/BadTonho/Graphite.git
git submodule update --init framework
```

Sem o submódulo, `framework/` fica vazia: o Graphite continua compilando e passando nos testes, mas as etapas do framework no `graphite-xtask verify` falham.

Para alterar o Vitral:

1. Edite, faça commit e push dentro de `framework/`. É um clone normal do repositório do Vitral, com histórico e `AGENTS.md` próprios.
2. No Graphite, faça commit do novo ponteiro do submódulo (`git add framework`), para que o Graphite registre qual commit do Vitral está usando.

Um commit do Graphite nunca contém arquivos do Vitral, só esse ponteiro.

## Regras

- **Uma direção só:** o Graphite pode depender do framework; o framework nunca depende do Graphite nem de código fora do próprio repositório. O teste `vitral_workspace_is_self_contained` garante isso.
- **Erros:** o framework não grava logs. Ele retorna os erros, e o Graphite os registra por `app::error_log` no nível de severidade adequado.
- **Textos:** o framework não tem traduções. O Graphite passa os textos que exibe.

## Adoção

O Graphite adota o Vitral componente por componente, a partir do estágio 3 do Vitral (componentes básicos; veja o [roadmap do Vitral](https://github.com/BadTonho/vitral/blob/main/docs/pt-BR/roadmap/roadmap.md)). O Graphite é a primeira aplicação real do Vitral, então problemas na API aparecem cedo, enquanto a regra de uso geral do Vitral mantém fora das crates principais o que só um editor precisa. Componentes específicos de editor ficam no Graphite ou em crates opcionais do Vitral.

### Runtime

O Graphite roda dentro do runtime do Vitral (`app/vitral_host.rs`): o Vitral é dono da janela e do loop de eventos, e o renderizador do Graphite desenha o workbench num `gpu_surface` dentro dela. É o único runtime; o Graphite não abre mais uma janela própria. A janela não tem decorações do sistema: a barra de título do Graphite a move, e o Vitral a redimensiona por uma faixa ao longo das bordas. Threads em segundo plano chegam ao loop por `app/event_proxy.rs`, que leva os eventos do Graphite (índices de arquivos prontos, avisos de servidores de linguagem e de terminais, resultados do controle de código-fonte, resultados de comandos, pedidos da linha de comando) ao loop quando ele está rodando; eventos enviados antes disso esperam e são entregues em ordem. Entre os eventos o loop executa `App::background_tick`: salvamentos e autosave, rascunhos, o host de extensões, plugins, páginas web, o depurador e comandos. Antes de a janela fechar, `App::stop_background_work` encerra processos, servidores de linguagem, o depurador e terminais. O conteúdo da janela (`build_window_content`), o passo ocioso do loop (`idle_step`) e o trabalho de cada frame antes da GPU (`WorkbenchPainter::draw_frame`) são funções que os [testes da bancada](../contributing/workbench-tests.md) também chamam, então os testes executam o mesmo código da janela.

O chrome é só do Vitral: a barra de título e seus menus, a barra de atividades, a barra de status, os seletores, os diálogos, os menus de contexto e os avisos são elementos do Vitral sobre a superfície, e tratam o próprio ponteiro e o próprio teclado. A superfície só recebe o que chega ao próprio workbench. Um clique nela está fora de qualquer seletor ou menu aberto, então o fecha antes de o workbench tratá-lo; os diálogos são modais e impedem que a superfície seja clicada. O Graphite mantém o estado e as ações por trás de cada parte (por exemplo, as linhas de um menu e o comando que cada linha executa), e o chrome lê esse estado a cada sincronização (`vitral_chrome/mod.rs`). Quando um comando precisa abrir uma parte do chrome, como Personalizar Layout abrindo o menu de layout, o Graphite registra o pedido e o chrome o abre na sincronização seguinte.

O Graphite lê a entrada nos tipos do próprio Vitral (`vitral::view`): a tecla e seu código físico (`Key`, `NamedKey`, `Code`), os modificadores, os botões do mouse, o deslocamento da roda em linhas ou pixels e os formatos do ponteiro. Todo tratador, dos atalhos à roda da barra lateral, os recebe como o Vitral os entrega, sem camada de conversão, e o `graphite-app` não depende do `winit`. Os atalhos escrevem uma tecla nomeada pelo nome em minúsculas, com as teclas de função como `f1`, `f2` e assim por diante.

### Views desenhadas pelo Graphite

Algumas views do workbench, como o Controle de Código-Fonte, têm um desenho próprio detalhado (as faixas do grafo de commits, ícones feitos em uma grade de pixels). Elas são escritas sobre a trait `Paint` (`app/window/paint.rs`) em vez do renderer do Graphite. Com o chrome nativo, elas desenham em uma `DrawList`, que `vitral_chrome/painted.rs` mostra com elementos nativos: retângulos em canvases e textos, ícones e imagens como elementos. A view também marca seus controles com `Paint::region`; cada região vira um elemento que recebe o foco do teclado (Enter ou Espaço clicam nele, Shift+F10 abre o seu menu) e que leitores de tela anunciam pelo papel e pelo nome. O ponteiro, a roda do mouse e as teclas chegam ao Graphite no mesmo ponto do workbench de antes, então a view mantém todo o comportamento, e a entrada de texto passa para campos reais do Vitral, como a mensagem de commit.

Views desenhadas assim hoje: Controle de Código-Fonte, Extensões (com a pesquisa como campo), o cabeçalho do painel inferior com as listas de Problemas e Saída, o painel do depurador, do Test Explorer e das portas (com a entrada do console de depuração como campo) o Explorador de Processos, e o painel do chat, o chat embutido e o formulário de conexão do chat (`vitral_chrome/chat.rs`, com o campo de mensagem, o prompt embutido e as linhas de texto da conexão como campos cujos modelos o Graphite monta em `chat/native_view.rs`). Uma draw list guarda os recortes que a view define (`Paint::set_clip`): retângulos são cortados neles e o resto do desenho aparece dentro de um quadro recortado. O painel inferior fica em parte na superfície do workbench: enquanto há terminais, só o cabeçalho é nativo, porque a grade do terminal continua no renderer do Graphite. Sobreposições que só recebem texto, como a barra de localizar e a pesquisa no projeto, são montadas direto com widgets do Vitral (`vitral_chrome/search.rs`), assim como o editor de Configurações (`vitral_chrome/settings.rs`), um diálogo modal cujo modelo, `SettingsEditorView`, o Graphite monta em `menus/settings_editor.rs`.

### Superfícies especializadas

Os motores próprios do Graphite continuam desenhando o que depende deles: o editor de texto (`graphite-text` com `graphite-syntax`), com gutters e minimapa, fica na superfície do workbench. O chrome nativo compõe o resto ao redor dele a partir de um modelo que o Graphite monta, `EditorChromeView` (`editing/editor_chrome_view.rs`), exibido por `vitral_chrome/editor_chrome.rs`: as trilhas de navegação de cada grupo como botões, uma barra de rolagem vertical ao lado do texto e as listas de sugestões e de correções rápidas. Essas camadas ficam no canto do workbench, sem tamanho próprio, então o ponteiro alcança o editor em todo lugar, exceto sobre o próprio chrome. A própria superfície é descrita aos leitores de tela como o editor focado (`vitral_chrome/editor_text.rs`, a partir do modelo em `editing/editor_text_view.rs`): uma entrada de texto de várias linhas com o nome do arquivo, contendo as linhas na tela com o cursor, a seleção e onde cada caractere é desenhado. Um leitor de tela que move a seleção ou dita texto chega ao editor pelo controle da superfície. Métodos de entrada compõem sobre o cursor do editor: a superfície recebe o texto em composição (`on_ime_preedit`) e informa ao Vitral onde está o cursor (`ime_area`), então a lista de candidatos abre ao lado dele. Os editores de diff e de mesclagem e o terminal também mantêm seus motores; `window/surface_regions.rs` descreve o que eles desenham (abas do editor e seus botões de fechar, os botões da comparação, conflitos de mesclagem, arquivos do diff de vários arquivos, texto do terminal) e `vitral_chrome/surface_regions.rs` coloca sobre isso elementos nativos que deixam o ponteiro passar para o motor, recebem o foco do teclado, acionam o controle no seu ponto com Enter ou Espaço e levam o papel, o nome e o texto que leitores de tela anunciam.

As páginas web (visualizações de extensões, editores personalizados, as pré-visualizações de Markdown e de imagens e o README da página de detalhes de uma extensão) passam pelo `vitral-webview` no chrome nativo. O `WebviewHost` (`tooling/webview.rs`) abre cada página sobre a superfície do workbench (`WebviewParent`), e `tooling/webview_shell.rs` a lista com o retângulo que seu dono informa. `vitral_chrome/web_pages.rs` coloca um elemento de webview para cada página listada, com a página como chave, então mover, redimensionar ou ocultar a página a mantém carregada. A camada vem depois das barras laterais e dos editores e antes dos popups: um popup sobre uma página a oculta enquanto estiver ali. As páginas seguem uma política estrita (scripts só onde permitidos, navegação limitada à própria origem da página, outros endereços https enviados ao navegador do sistema, downloads e pedidos de permissão recusados) e guardam seus dados na pasta de configuração do Graphite. O Vitral não consegue colocar páginas dentro de janelas Wayland, então no Wayland as páginas não são exibidas e o log de erros registra o motivo.

## Verificações

O framework tem build, lint e testes próprios:

```sh
cargo fmt --all --manifest-path framework/Cargo.toml -- --check
cargo clippy --workspace --all-targets --manifest-path framework/Cargo.toml -- -D warnings
cargo test --workspace --manifest-path framework/Cargo.toml
```

`cargo run -p graphite-xtask -- verify` executa esses comandos depois das verificações do próprio Graphite.

A CI baixa o submódulo no commit do Vitral fixado pelo Graphite e executa as mesmas três verificações. O Vitral também tem uma CI própria, no Windows e no Linux, no repositório dele.
