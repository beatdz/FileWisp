<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Encontre qualquer arquivo do seu PC assim que digitar o nome.</b> Gratuito, pequeno, sem anúncios e sem internet. Para Windows 10 e 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Versão inicial: ainda há muitos erros.** As correções estão a caminho. Conhecido até agora: no Windows 10, uma linha clara e fina e uma sombra irregular nos cantos arredondados da janela.

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
[日本語](README.ja.md) ·
[한국어](README.ko.md) ·
[Español](README.es.md) ·
**Português (Brasil)** ·
[Français](README.fr.md) ·
[Deutsch](README.de.md) ·
[Italiano](README.it.md) ·
[Русский](README.ru.md) ·
[Українська](README.uk.md) ·
[Polski](README.pl.md) ·
[Türkçe](README.tr.md) ·
[العربية](README.ar.md) ·
[فارسی](README.fa.md) ·
[हिन्दी](README.hi.md) ·
[বাংলা](README.bn.md) ·
[Bahasa Indonesia](README.id.md) ·
[ไทย](README.th.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../screenshot-dark.png">
  <img src="../screenshot-light.png" alt="FileWisp mostrando resultados de uma pesquisa">
</picture>

## Como baixar

1. Abra a [página de download](https://github.com/beatdz/FileWisp/releases/latest) e baixe o arquivo para o seu PC:

   | Seu PC | O arquivo termina em |
   |---|---|
   | Quase todos os PCs (Intel ou AMD) | `windows-x64.zip` |
   | PC antigo com Windows de 32 bits | `windows-x86.zip` |
   | PC com chip Snapdragon ou outro chip ARM | `windows-arm64.zip` |

2. Abra o zip e clique duas vezes em **FileWisp**.
3. Escolha o seu idioma e depois **Instalar** ou **Executar uma vez**. O Windows vai pedir que você confirme.

> [!WARNING]
> **O FileWisp ainda não tem assinatura de código**, porque um certificado de assinatura custa dinheiro. O Windows pode
> mostrar "O Windows protegeu o computador". Só continue se você baixou o arquivo da página acima: escolha **Mais
> informações** e depois **Executar assim mesmo**. Alguns antivírus também podem reclamar. Como conferir o que você
> baixou: [Conferir o arquivo](../../README.md#check-the-file).

## Como usar

- **Digite uma parte do nome.** Os resultados aparecem na hora. Acentos e maiúsculas não fazem diferença, em nenhum idioma.
- **Clique em um ícone** para ver só pastas, imagens, vídeos, áudios, documentos, arquivos compactados ou programas.
- **Clique duas vezes** em um arquivo para abri-lo. **Clique com o botão direito** para todo o resto, como no Explorador de Arquivos.
- **Tema claro ou escuro, 91 idiomas e o resto** ficam no botão **⋯**.
- **Ao fechar a janela**, o FileWisp continua pronto perto do relógio. Para encerrá-lo de vez, escolha **Sair**.

## É seguro?

- Ele lê apenas o nome, o tamanho e a data dos seus arquivos. Nunca olha o que há dentro deles.
- Nunca usa a internet, e não há conta, rastreamento nem anúncios.
- Nunca mexe nos seus arquivos por conta própria. Eles só são movidos ou alterados quando você faz isso; antes de
  excluir, ele pergunta, e o que for excluído vai para a Lixeira.
- Para removê-lo, escolha **Desinstalar** nas Configurações do Windows. Seus arquivos continuam como estão.

## Feito por IA, sem esconder

O FileWisp é um produto feito por IA. A ideia foi de [beatdz](https://github.com/beatdz), que usa o programa e disse à
IA o que criar. A IA, o Claude, da Anthropic (por meio do Claude Code), escreveu o programa em Rust, junto com os testes,
estes textos e todas as traduções. beatdz testou o programa e deu orientações. Não presuma que uma pessoa tenha conferido
cada linha de código, nem que falantes nativos tenham revisado as traduções. Correções são bem-vindas.

<!-- facts -->
**Até esta página do GitHub e este README foram escritos pela IA.** Nas palavras de beatdz, a parte humana do trabalho foi “ngồi chơi xơi nước”. Literalmente, “ficar sentado à toa, bebendo água”: uma expressão vietnamita para quem não trabalha nada e mesmo assim come e aproveita os benefícios. Costuma ser dita com deboche, sobre gente preguiçosa ou encostada.

<table>
<tr><td>Modelo de IA</td><td>Claude Opus 5.6. Agentes auxiliares com o Claude Sonnet 5.6 fizeram a maior parte das traduções</td></tr>
<tr><td>Nível de esforço (effort)</td><td><code>xhigh</code>, em todo o trabalho</td></tr>
<tr><td>Início</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Fim (versão 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Tempo gasto</td><td>cerca de 2 h 37 min, do primeiro pedido até esta versão</td></tr>
<tr><td>Custo</td><td>cerca de US$ 91 de uso de IA pelos preços públicos da API da Anthropic, calculados a partir do registro da sessão. É uma estimativa, não uma fatura</td></tr>
</table>
<!-- /facts -->

**A ideia vem do [Everything](https://www.voidtools.com), da voidtools**, o programa que mostrou como a busca de arquivos
pode ser rápida. A vontade era ter algo mais rápido, mais leve e melhor. Esse é o objetivo, não o resultado de um teste:
o FileWisp é novo, não foi medido em comparação com o Everything, e o Everything faz muitas coisas que o FileWisp não
faz. O FileWisp não contém código do Everything e não tem nenhuma ligação com a voidtools.

<!-- thanks -->
**Obrigado ao [Everything](https://www.voidtools.com), da voidtools,** pela ideia e por um produto muito bom. Vale muito a pena experimentar o Everything antes de usar o FileWisp. Se quiser fazer uma doação, [doe para a voidtools](https://www.voidtools.com/donate/) em vez do FileWisp.

<!-- star -->
E um agradecimento a [beatdz](https://github.com/beatdz) pela primeira estrela. Sim, é a própria conta dona deste projeto. 😄

## Mais informações

A sintaxe de pesquisa, os limites, a segurança, a compilação a partir do código-fonte e a licença estão no
[README em inglês](../../README.md#for-technical-users). O FileWisp é gratuito para qualquer uso, sob a licença MIT ou a
Unlicense.
