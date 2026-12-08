# Temas de cores e Graphite Simple

**Engrenagem de configurações → Temas** (e **Arquivo → Preferências → Temas**) lista **Escuro** e **Claro**, seguidos de todos os temas de cores instalados, com uma marca no tema ativo. Escolher um tema o aplica na hora e grava `workbench.colorTheme` no `settings.json` do perfil; escolher **Escuro** ou **Claro** remove essa configuração. Os temas vêm de configurações importadas, de extensões ativas que contribuem temas, de plugins nativos e dos temas que acompanham o Graphite.

## Graphite Simple

O Graphite Simple é um tema escuro limpo e neutro que acompanha o aplicativo e é instalado no perfil ao iniciar, então aparece no menu sem nenhuma configuração. Ele também é publicado como pacote de tema independente em [assets/themes/graphite-simple/](../../../assets/themes/graphite-simple/) (`package.json` mais um arquivo JSON de tema, sem código), que pode ser instalado como qualquer extensão que contribui temas.

| Elemento | Cor |
|---|---|
| Fundo do editor | `#1e1e1e` |
| Texto do editor | `#d4d4d4` |
| Barra lateral | `#252526` |
| Barra de atividades | `#333333` |
| Barra de status | `#007acc` |
| Palavra-chave / função / tipo | `#569cd6` / `#dcdcaa` / `#4ec9b0` |
| String / número / comentário | `#ce9178` / `#b5cea8` / `#6a9955` |

Para selecioná-lo sem o menu, use `"workbench.colorTheme": "Graphite Simple"`. Veja a [API de extensões](extension-api.md) para saber como os temas contribuídos são aplicados.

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
| Colchetes nível 1 / 2 / 3 | `#ffd700` / `#da70d6` / `#179fff` | `#b8860b` / `#9932cc` / `#1f6fd0` |

Para selecionar qualquer uma das variantes diretamente, defina `"workbench.colorTheme"` como `"Graphite Classic Dark"` ou `"Graphite Classic Light"`.
