# Temas e Graphite Simple

**Engrenagem de configurações → Temas** (e **Arquivo → Preferências → Temas**) lista primeiro os temas visuais, com o **Graphite Simple** no topo, depois **Claro** e então todos os temas de cores instalados, com uma marca no tema ativo. Escolher um tema o aplica na hora e grava o nome dele em `workbench.colorTheme` no `settings.json` do perfil; escolher **Claro** remove essa configuração e mantém a paleta clara integrada. Sem `workbench.colorTheme` e com a paleta escura, o tema ativo é o Graphite Simple.

Existem dois tipos de tema:

- **Temas visuais** definem todo o visual da área de trabalho: cores, fonte da interface, cantos, sombras, tamanhos dos menus e o jeito como menus e diálogos aparecem. As cores e o brilho deles são fixos, então `workbench.colorCustomizations` não os altera.
- **Temas de cores** definem só cores. Eles vêm de configurações importadas, de extensões ativas que contribuem temas, de plugins nativos e dos temas que acompanham o Graphite. São desenhados com a fonte, os cantos e os menus do Graphite Simple, e `workbench.colorCustomizations` se aplica sobre eles.

O alto contraste (**Alternar alto contraste**) é uma configuração de acessibilidade e se aplica sobre qualquer tema.

## Graphite Simple

O Graphite Simple é o tema visual padrão do Graphite: um visual escuro e neutro, com texto de interface monoespaçado, cantos retos, sem sombras e menus planos. Ele é embutido no aplicativo e **não pode ser alterado**:

- A definição dele é código ([visual_themes/graphite_simple.rs](../../../crates/graphite-app/src/visual_themes/graphite_simple.rs)), travada por [graphite_simple.lock.json](../../../crates/graphite-app/src/visual_themes/graphite_simple.lock.json). Um teste falha se qualquer valor for diferente do arquivo de trava. Um visual novo é um tema novo, nunca uma edição do Graphite Simple.
- Nenhum arquivo de tema pode substituí-lo. Um arquivo no perfil com o mesmo nome é recusado, e um tema de cores com esse nome fica oculto no menu.

| Elemento | Valor |
|---|---|
| Fundo / texto do editor | `#1e1e1e` / `#d4d4d4` |
| Números de linha / cursor / linha ativa | `#858585` / `#aeafad` / `#37373d` |
| Barra lateral / barra de atividades / barra de status | `#252526` / `#333333` / `#007acc` |
| Palavra-chave / função / tipo | `#569cd6` / `#dcdcaa` / `#4ec9b0` |
| String / número / comentário / variável | `#ce9178` / `#b5cea8` / `#6a9955` / `#9cdcfe` |
| Texto da interface | Monoespaçado, altura de linha 1,4, peso 400 |
| Cantos / sombras | 0 px / nenhuma |
| Linhas de menu | 26 px de altura, largura mínima de 220 px |
| Menus, diálogos e caixas de hover | Aparecem e somem na hora, sem animação |

Para selecioná-lo sem o menu, defina `"workbench.colorTheme": "Graphite Simple"`, ou deixe a configuração de fora com a paleta escura.

Versões anteriores traziam o Graphite Simple como tema de cores. Esse arquivo é removido do perfil ao iniciar; o nome agora seleciona o tema visual.

## Temas visuais de fora do Graphite

Um tema visual também pode ser um arquivo JSON na pasta `visual-themes` do perfil (`<perfil>/visual-themes/<nome>.json`). Os arquivos são carregados em ordem de nome e aparecem no menu Temas depois dos temas embutidos. Todos os campos, menos `name`, são opcionais; um campo ausente usa o valor do Graphite Simple.

```json
{
  "name": "Ocean",
  "appearance": "light",
  "colors": {
    "editor.background": "#eef6ff",
    "sideBar.background": "#e1ecf7",
    "statusBar.background": "#1f6fd0"
  },
  "typography": { "family": "sans-serif", "lineHeight": 1.3, "weight": 400 },
  "shape": { "cornerRadius": 4, "shadows": true },
  "menus": { "rowHeight": 28, "minWidth": 240 },
  "motion": { "overlayDurationMs": 120, "overlaySlide": 4 }
}
```

- `appearance`: `dark` ou `light`; as cores não listadas vêm dessa paleta.
- `colors`: as chaves que os temas de cores usam: `editor.background`, `editor.foreground`, `editorLineNumber.foreground`, `editorCursor.foreground`, `editor.lineHighlightBackground`, `sideBar.background`, `activityBar.background`, `statusBar.background` e `syntax.keyword`, `syntax.function`, `syntax.type`, `syntax.string`, `syntax.number`, `syntax.comment`, `syntax.variable`.
- `typography.family`: `monospace`, `sans-serif`, `serif` ou `{ "named": "Nome da Fonte" }` para uma fonte instalada.
- `menus`: `rowHeight`, `verticalPadding`, `rowInset`, `markColumn`, `trailingPadding`, `shortcutGap`, `separatorHeight`, `separatorInset`, `minWidth`, em pixels lógicos.
- `motion`: `overlayDurationMs`, quanto tempo menus, diálogos e outras camadas levam para aparecer e sumir (0 a 1000; 0 mostra na hora), e `overlaySlide`, quanto elas deslizam ao aparecer (0 a 64 pixels lógicos; 0 só esmaece). Quando o sistema pede menos movimento, as camadas sempre aparecem e somem na hora.

Um arquivo é recusado, e o motivo registrado uma vez no log de erros `medium`, quando não é JSON válido, tem um campo desconhecido, não tem nome, usa o nome de um tema embutido ou de um arquivo anterior, ou tem um tamanho ou movimento fora do intervalo.

## Adicionar um tema visual embutido

Os temas do próprio Graphite são escritos em código. Adicione um módulo ao lado de [graphite_simple.rs](../../../crates/graphite-app/src/visual_themes/graphite_simple.rs) que retorne um `VisualTheme` e liste-o em `built_in()` em [registry.rs](../../../crates/graphite-app/src/visual_themes/registry.rs). Mantenha o Graphite Simple em primeiro: ele é o padrão.

## Graphite Classic (Escuro e Claro)

`Graphite Classic Dark` e `Graphite Classic Light` preservam as paletas originais escura e clara do Graphite como temas embutidos e selecionáveis. Ambos são instalados automaticamente no perfil ao iniciar e também ficam disponíveis como pacote independente em [assets/themes/graphite-classic/](../../../assets/themes/graphite-classic/).

| Elemento | Graphite Classic Dark | Graphite Classic Light |
|---|---|---|
| Fundo do editor | `#1e1e1e` | `#ffffff` |
| Texto do editor | `#d4d4d4` | `#1e1e1e` |
| Números de linha / cursor | `#858585` / `#aeafad` | `#616161` / `#202020` |
| Linha ativa | `#37373d` | `#d6ebff` |
| Barra lateral | `#252526` | `#f3f3f3` |
| Barra de atividades | `#333333` | `#e8e8e8` |
| Barra de status | `#007acc` | `#005a9e` |
| Palavra-chave / função / tipo | `#569cd6` / `#dcdcaa` / `#4ec9b0` | `#0000ff` / `#795e26` / `#267f99` |
| String / número / comentário | `#ce9178` / `#b5cea8` / `#6a9955` | `#a31515` / `#098658` / `#008000` |
| Variável / propriedade | `#9cdcfe` | `#001080` |
| Colchetes nível 1 / 2 / 3 | `#ffd700` / `#da70d6` / `#179fff` | `#946c00` / `#9932cc` / `#1f6fd0` |

Para selecionar qualquer uma das variantes diretamente, defina `"workbench.colorTheme"` como `"Graphite Classic Dark"` ou `"Graphite Classic Light"`.
