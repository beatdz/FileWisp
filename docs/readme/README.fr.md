<p align="center"><img src="../icon.png" width="96" alt=""></p>

<h1 align="center">FileWisp</h1>

<p align="center"><b>Trouvez n’importe quel fichier de votre PC dès que vous tapez son nom.</b> Gratuit, petit, sans publicité et sans Internet. Pour Windows 10 et 11.</p>

<p align="center" dir="ltr">From Vietnam with Love <img src="../vietnam.svg" height="14" alt="🇻🇳"></p>

<!-- status -->
> [!IMPORTANT]
> **Version initiale : il reste beaucoup de bogues.** Les corrections arrivent. Connu à ce jour : sous Windows 10, une fine ligne claire et une ombre irrégulière aux coins arrondis de la fenêtre.

[English](../../README.md) ·
[Tiếng Việt](README.vi.md) ·
[简体中文](README.zh-Hans.md) ·
[繁體中文](README.zh-Hant.md) ·
[日本語](README.ja.md) ·
[한국어](README.ko.md) ·
[Español](README.es.md) ·
[Português (Brasil)](README.pt-BR.md) ·
**Français** ·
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
  <img src="../screenshot-light.png" alt="FileWisp affichant des résultats de recherche">
</picture>

## Télécharger

1. Ouvrez la [page de téléchargement](https://github.com/beatdz/FileWisp/releases/latest) et prenez le fichier qui correspond à votre PC :

   | Votre PC | Le fichier se termine par |
   |---|---|
   | Presque tous les PC (Intel ou AMD) | `windows-x64.zip` |
   | Ancien PC avec Windows 32 bits | `windows-x86.zip` |
   | PC avec une puce Snapdragon ou une autre puce ARM | `windows-arm64.zip` |

2. Ouvrez le fichier zip et double-cliquez sur **FileWisp**.
3. Choisissez votre langue, puis **Installer** ou **Exécuter une fois**. Windows vous demande de confirmer.

> [!WARNING]
> **FileWisp n’a pas encore de signature de code**, car un certificat de signature coûte de l’argent. Windows peut
> afficher « Windows a protégé votre ordinateur ». Ne continuez que si vous avez téléchargé le fichier depuis la page
> ci-dessus : choisissez **Informations complémentaires**, puis **Exécuter quand même**. Certains antivirus peuvent
> aussi protester. Pour vérifier votre téléchargement : [Vérifier le fichier](../../README.md#check-the-file).

## Utiliser FileWisp

- **Tapez une partie du nom.** Les résultats s’affichent aussitôt. Les accents et les majuscules ne comptent pas, quelle que soit la langue.
- **Cliquez sur une icône** pour voir seulement les dossiers, les images, les vidéos, les fichiers audio, les documents, les archives ou les programmes.
- **Double-cliquez** sur un fichier pour l’ouvrir. **Faites un clic droit** pour tout le reste, comme dans l’Explorateur de fichiers.
- **Le thème clair ou sombre, 91 langues et tout le reste** se trouvent derrière le bouton **⋯**.
- **Quand vous fermez la fenêtre**, FileWisp reste prêt près de l’horloge. Pour l’arrêter complètement, choisissez **Quitter**.

## Est-ce sûr ?

- Il lit seulement le nom, la taille et la date de vos fichiers. Il ne regarde jamais leur contenu.
- Il n’utilise jamais Internet ; il n’y a ni compte, ni suivi, ni publicité.
- Il ne touche jamais à vos fichiers de lui-même. Ils ne sont déplacés ou modifiés que lorsque vous le faites ; avant de
  supprimer, il demande confirmation, et le fichier va dans la Corbeille.
- Pour l’enlever, choisissez **Désinstaller** dans les Paramètres de Windows. Vos fichiers restent tels quels.

## Fait par une IA, sans le cacher

FileWisp est un produit fait par une IA. L’idée vient de [beatdz](https://github.com/beatdz), qui utilise le programme et
a dit à l’IA quoi créer. L’IA, Claude d’Anthropic (via Claude Code), a écrit le programme en Rust, avec les tests, ces
textes et toutes les traductions. beatdz a essayé le programme et donné des indications. Ne partez pas du principe qu’une
personne a vérifié chaque ligne de code, ni que des locuteurs natifs ont vérifié les traductions. Les corrections sont
les bienvenues.

<!-- facts -->
**Même cette page GitHub et ce README ont été écrits par l’IA.** Pour décrire la part humaine du travail, beatdz dit : “ngồi chơi xơi nước”. Littéralement « rester assis à ne rien faire et boire de l’eau », c’est une expression vietnamienne pour qui ne travaille pas du tout mais mange et profite quand même. Elle est en général moqueuse et vise les paresseux et les profiteurs.

<table>
<tr><td>Modèle d’IA</td><td>Claude Opus 5.6. Des agents auxiliaires utilisant Claude Sonnet 5.6 ont fait la plus grande partie des traductions</td></tr>
<tr><td>Niveau d’effort (effort)</td><td><code>xhigh</code>, pour tout le travail</td></tr>
<tr><td>Début</td><td>2027-01-01 23:17 (UTC+7)</td></tr>
<tr><td>Fin (version 0.0.1)</td><td>2027-01-02 01:55 (UTC+7)</td></tr>
<tr><td>Temps passé</td><td>environ 2 h 37 min, de la première demande à cette version</td></tr>
<tr><td>Coût</td><td>environ 91 USD d’utilisation de l’IA aux prix publics de l’API d’Anthropic, calculés à partir du journal de la session. C’est une estimation, pas une facture</td></tr>
</table>
<!-- /facts -->

**L’idée vient d’[Everything](https://www.voidtools.com) de voidtools**, le logiciel qui a montré à quel point la
recherche de fichiers peut être rapide. L’envie était d’avoir quelque chose de plus rapide, de plus léger et de meilleur.
C’est un objectif, pas le résultat d’un test : FileWisp est nouveau, il n’a pas été mesuré face à Everything, et
Everything sait faire beaucoup de choses que FileWisp ne sait pas faire. FileWisp ne contient aucun code d’Everything et
n’a aucun lien avec voidtools.

<!-- thanks -->
**Merci à [Everything](https://www.voidtools.com), de voidtools,** pour l’idée et pour un très bon produit. Everything mérite vraiment d’être essayé avant d’utiliser FileWisp. Si vous souhaitez faire un don, [faites-le à voidtools](https://www.voidtools.com/donate/) plutôt qu’à FileWisp.

<!-- star -->
Et merci à [beatdz](https://github.com/beatdz) pour la toute première étoile. Oui, c’est bien le compte propriétaire de ce projet. 😄

## En savoir plus

La syntaxe de recherche, les limites, la sécurité, la compilation à partir du code source et la licence sont décrites
dans le [README en anglais](../../README.md#for-technical-users). FileWisp est gratuit pour tout usage, sous licence MIT
ou Unlicense.
