# Visão Geral da Arquitetura

## Crates

```
graphite-app ──► vitral              (janela, loop de eventos, chrome nativo)
           ├─► graphite-render     (wgpu + cosmic-text, desenhado num gpu_surface do Vitral)
           ├─► graphite-text       (buffer com ropey)
           ├─► graphite-workspace  (crate ignore)
           └─► graphite-syntax     (tree-sitter)
```

## Responsabilidades dos módulos

- `graphite-core-api` fornece contratos de serviços independentes da interface e dados serializáveis. `graphite-extension-host` fornece um supervisor reutilizável de processos e simulador Rust ativado explicitamente. O LSP usa os mesmos serviços com transporte e ciclo de vida próprios por instância. Consulte [Serviços e host simulado](services-host.md).
- `graphite-app` separa eventos da janela, entrada do editor, operações de documentos, desenho, acessibilidade, tema e integrações com LSP e terminal em `app/`. Os módulos de configuração separam preferências, temas, snippets, caminhos e importação do VS Code; os módulos de LSP separam gerenciador, processo, distribuição de mensagens e conversão do protocolo. O estado da janela é agrupado por área em vez de ficar em campos soltos do `App`: o estado do controle de código-fonte fica em `ScmState` (`app/source_control/state.rs`), acessado como `app.scm`.
- `graphite-text` separa entrada e saída de arquivos, edições e histórico, e navegação do cursor. `graphite-workspace` separa a busca no projeto da listagem de pastas.
- `graphite-render` separa a modelagem do texto e rasterização de glifos do pipeline da GPU. Ele não tem janela nem superfície próprias: usa o device e a fila do `gpu_surface` do Vitral e grava cada quadro na textura e no command encoder que o Vitral lhe entrega, e o Vitral envia e mostra o quadro. `graphite-syntax` mantém os mecanismos de realce incremental e de documento completo em módulos distintos.

## Renderização

- **Stack de UI:** o framework Vitral (`framework/`) é dono da janela, da entrada, da acessibilidade e do chrome nativo; o renderizador do Graphite, sobre `wgpu` (desenho na GPU) e `cosmic-text` (shaping, fontes, bidi, fallback), desenha o editor e os outros motores num `gpu_surface` do Vitral. Veja [Framework de UI](ui-framework.md).
- **Pipeline:** um único pipeline de quads texturizados. Retângulos amostram um bloco sólido 2×2 reservado no atlas; glifos amostram um atlas de cobertura `R8` preenchido sob demanda por um empacotador de prateleiras.
- **Cache de texto:** linhas já moldadas são cacheadas por `(texto, tamanho da fonte)`; cada glifo é rasterizado uma vez por `CacheKey`.
- **Formato da superfície:** não-sRGB quando disponível, para que as cores apareçam como definidas.
- **Recorte:** retângulos e glifos são recortados aos limites do editor, com as coordenadas de textura ajustadas para glifos parcialmente visíveis. A mesma operação poderá delimitar painéis divididos.

## Texto e highlighting

- O texto fica em um `ropey::Rope`; o cursor é um deslocamento em caracteres. Toda edição incrementa um contador `revision`.
- Documentos usam chaves estáveis e compartilham texto/histórico entre views. Cada view mantém exclusivamente seleções, scroll, composição IME e navegação da seleção. Sessões de edição por empréstimo remapeiam as demais views e sincronizam o LSP; undo/redo preservam o foco. Consulte [Documento e view](document-view.md). A verificação nativa de UI/GPU está pendente no Windows e no Linux.
- O mapeamento de linhas visuais calcula quebras e converte posições de caracteres Unicode e colunas do ponteiro sem alterar o documento. A renderização, o ponteiro e o movimento vertical do cursor usam esse mapeamento quando a quebra está ativa; a verificação interativa permanece pendente.
- `graphite-syntax` oferece parsing incremental do tree-sitter sobre blocos da Rope e um mecanismo para o documento completo; ambos devolvem spans por linha (intervalos de bytes) com uma `Class` semântica. O realce incremental mantém a árvore sintática em dia a cada mudança (`update`), mas só consulta os spans das linhas pedidas (`highlight_rows`); as linhas que uma mudança pode ter afetado ficam desatualizadas até serem mostradas. O app pede as linhas que suas views mostram, então abrir ou editar um arquivo grande custa o parse mais as linhas na tela, não o documento inteiro. O app mapeia classes para cores.
- O parse roda fora do laço de eventos (`documents/syntax_worker.rs`): o realce de cada documento fica atrás de um `DocumentSyntax`, que envia cada nova revisão, com suas mudanças, a um pequeno pool de threads de fundo. Os trabalhos de um documento rodam um por vez e em ordem, e as mudanças enviadas enquanto um roda se juntam ao próximo. Um quadro espera até 8 ms pelo resultado, então um arquivo pequeno é desenhado com as cores novas na hora; um grande é desenhado com as cores anteriores, deslocadas com as linhas inseridas e removidas, até o resultado acordar o laço de eventos. As linhas que entram na tela por rolagem enquanto a árvore está em dia são realçadas no próprio laço de eventos, na hora. Os recursos que leem a árvore sintática (sticky scroll, breadcrumbs, outline, Ir para Símbolo) usam o snapshot da árvore do último parse; a seleção inteligente espera a árvore do texto atual.

## Comandos

`CommandRegistry` centraliza metadados, alvos explícitos, enablement e resultados tipados. Handlers por domínio compartilham a entrada para teclado, widgets e acessibilidade. Contextos globais, de views e de widgets são resolvidos por seus ancestrais. Workers devolvem resultados ao event loop com verificações de cancelamento e versão; edições em views sem foco preservam o foco. Consulte [Comandos e contexto](commands-context.md).

## Loop de eventos

O loop espera por entrada ou por um evento de uma thread em segundo plano; ele não faz polling. Uma thread que deixa resultados numa fila lida pelo loop (gravação de arquivos, mensagens do adaptador de depuração, mensagens de páginas web) chama `app::wake::request`, que envia um único aviso agrupado. Extension hosts, tarefas, servidores de linguagem e kernels de notebook enviam seus próprios eventos. Enquanto há trabalho em segundo plano, o loop também verifica prazos a cada 250 ms.

## Plataformas

Windows e Linux; as diferenças de plataforma ficam a cargo do Vitral, do `wgpu` e do `cosmic-text`.

Nunca duplique uma conexão TCP com `TcpStream::try_clone`. No Windows a cópia é herdável, então todo processo iniciado depois (um terminal, uma tarefa, um kernel de notebook, um comando executado pelo Chat) fica com a conexão, e fechá-la no Graphite não a encerra. Leia e escreva por meio de `&TcpStream`, que implementa `Read` e `Write`, e compartilhe uma conexão entre threads com `Arc<TcpStream>`. Sockets retornados por `TcpListener::accept` e arquivos duplicados com `File::try_clone` não são herdáveis.

## Limitações conhecidas

- O parse incremental do tree-sitter e seus intervalos alterados percorrem todos os filhos de um nó, então, depois de uma edição dentro de um item muito longo (uma função de dezenas de milhares de instruções), as cores novas levam cerca de 0,1 s para aparecer.
- Num arquivo de cerca de 100.000 linhas o parse incremental leva cerca de 60 ms, então, por alguns quadros depois de cada edição, as linhas editadas mantêm as cores anteriores.
- No Windows, cerca de 1,4 s da partida passam entre a inicialização do próprio Graphite e o primeiro quadro, dentro da preparação da janela e da GPU no framework; isso foi medido, mas ainda não detalhado.
- O cache de glifos nunca é limpo.
- Glifos coloridos (emoji) são desenhados como máscaras de alpha.
- A verificação interativa da janela e da recuperação da GPU ainda está pendente no Windows e no Linux.

