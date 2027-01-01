<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Encuentra cualquier archivo de tu PC en cuanto escribes su nombre.</b> Gratis, pequeño, sin anuncios y sin internet. Para Windows 10 y 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Versión inicial: todavía tiene muchos errores.** Se están corrigiendo. Conocido hasta ahora: en Windows 10, una línea clara y fina y una sombra irregular en las esquinas redondeadas de la ventana.

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
[日本語](README.ja.md) ·
[한국어](README.ko.md) ·
**Español** ·
[Português (Brasil)](README.pt-BR.md) ·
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
  <img src="../screenshot-light.png" alt="FileWisp mostrando resultados de búsqueda">
</picture>

## Cómo conseguirlo

1. Abre la [página de descargas](https://github.com/beatdz/FileWisp/releases/latest) y descarga el archivo para tu PC:

   | Tu PC | El archivo termina en |
   |---|---|
   | Casi cualquier PC (Intel o AMD) | `windows-x64.zip` |
   | PC antiguo con Windows de 32 bits | `windows-x86.zip` |
   | PC con un chip Snapdragon u otro chip ARM | `windows-arm64.zip` |

2. Abre el zip y haz doble clic en **FileWisp**.
3. Elige tu idioma y después **Instalar** o **Ejecutar una vez**. Windows te pedirá que confirmes.

> [!WARNING]
> **FileWisp todavía no tiene firma de código**, porque un certificado de firma cuesta dinero. Puede que Windows muestre
> «Windows protegió su PC». Continúa solo si has descargado el archivo desde la página de arriba: elige **Más
> información** y después **Ejecutar de todas formas**. Algunos antivirus también pueden avisar. Cómo comprobar lo que
> has descargado: [Comprobar el archivo](../../README.md#check-the-file).

## Cómo se usa

- **Escribe una parte del nombre.** Los resultados aparecen al momento. Los acentos y las mayúsculas no importan, en ningún idioma.
- **Haz clic en un icono** para ver solo carpetas, imágenes, vídeos, audio, documentos, archivos comprimidos o programas.
- **Haz doble clic** en un archivo para abrirlo. **Haz clic con el botón derecho** para todo lo demás, como en el Explorador de archivos.
- **El tema claro u oscuro, 91 idiomas y todo lo demás** están en el botón **⋯**.
- **Al cerrar la ventana**, FileWisp sigue listo junto al reloj. Para cerrarlo del todo, elige **Salir**.

## ¿Es seguro?

- Solo lee el nombre, el tamaño y la fecha de tus archivos. Nunca mira lo que hay dentro.
- Nunca usa internet, y no hay cuentas, ni seguimiento, ni anuncios.
- Nunca toca tus archivos por su cuenta. Solo se mueven o cambian cuando lo haces tú; antes de borrar te pregunta, y lo
  borrado va a la Papelera de reciclaje.
- Para quitarlo, elige **Desinstalar** en la Configuración de Windows. Tus archivos se quedan como están.

## Hecho por una IA, y sin ocultarlo

FileWisp es un producto hecho por una IA. La idea fue de [beatdz](https://github.com/beatdz), que usa el programa y le
dijo a la IA qué debía crear. La IA, Claude, de Anthropic (a través de Claude Code), escribió el programa en Rust, junto
con las pruebas, estos textos y todas las traducciones. beatdz probó el programa y dio indicaciones. No des por hecho que
una persona haya revisado cada línea de código, ni que hablantes nativos hayan revisado las traducciones. Las
correcciones son bienvenidas.

<!-- facts -->
**Hasta esta página de GitHub y este README los escribió la IA.** Así describe beatdz la parte humana del trabajo: “ngồi chơi xơi nước”. Literalmente, «estar sentado sin hacer nada y bebiendo agua»: un modismo vietnamita para quien no trabaja en absoluto y aun así come y disfruta de los beneficios. Suele decirse con sorna, de gente vaga o aprovechada.

<table>
<tr><td>Modelo de IA</td><td>Claude Opus 5.6. Agentes auxiliares con Claude Sonnet 5.6 hicieron la mayor parte de las traducciones</td></tr>
<tr><td>Nivel de esfuerzo (effort)</td><td><code>xhigh</code>, en todo el trabajo</td></tr>
<tr><td>Inicio</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Fin (versión 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Tiempo empleado</td><td>unas 2 h 37 min, desde la primera petición hasta esta versión</td></tr>
<tr><td>Coste</td><td>unos 91 USD de uso de IA a los precios públicos de la API de Anthropic, calculados a partir del registro de la sesión. Es una estimación, no una factura</td></tr>
</table>
<!-- /facts -->

**La idea viene de [Everything](https://www.voidtools.com), de voidtools**, el programa que demostró lo rápida que puede
ser la búsqueda de archivos. El deseo era tener algo más rápido, más ligero y mejor. Ese es el objetivo, no el resultado
de una prueba: FileWisp es nuevo, no se ha medido frente a Everything, y Everything puede hacer muchas cosas que
FileWisp no puede. FileWisp no contiene código de Everything ni tiene ninguna relación con voidtools.

<!-- thanks -->
**Gracias a [Everything](https://www.voidtools.com), de voidtools,** por la idea y por un producto muy bueno. Vale mucho la pena probar Everything antes de usar FileWisp. Si quiere donar, [done a voidtools](https://www.voidtools.com/donate/) en lugar de a FileWisp.

<!-- star -->
Y gracias a [beatdz](https://github.com/beatdz) por la primera estrella. Sí, es la misma cuenta a la que pertenece este proyecto. 😄

## Más información

La sintaxis de búsqueda, los límites, la seguridad, la compilación a partir del código fuente y la licencia están en el
[README en inglés](../../README.md#for-technical-users). FileWisp es gratis para cualquier uso, con licencia MIT o
Unlicense.
