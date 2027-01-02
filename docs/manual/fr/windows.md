# Windows

Xylem se compile aussi pour Windows (Windows Terminal ou la console classique).
Il y passe les tests automatisés, mais n'a pas encore été utilisé au quotidien ;
attendez-vous donc à quelques aspérités. Ce qui change :

- **Attributs** (`A`) modifie R, H, S et A : `RA` définit
  exactement ceux-ci, `+H -A` en active ou en désactive certains. La liste des
  fichiers les affiche sous la forme `r-sa`.
- Les fichiers et répertoires **cachés** sont ceux qui portent l'attribut H (un
  nom commençant par un point est un nom ordinaire).
- **eXécuter** et **Éditer** passent par `cmd`, avec les noms entre guillemets
  doubles. Un `%NOM%` à l'intérieur d'un nom de fichier reste interprété par
  `cmd`.
- L'éditeur par défaut est `notepad`, `O` utilise `start` et Ctrl+B propose
  `xy-batch.bat` (commençant par `@echo off`).
- Supprimer un fichier en lecture seule le supprime, comme le fait `rm` sous
  Linux.
- La copie de liens symboliques nécessite le mode développeur ou les droits
  d'administrateur.
- Le mode d'affichage propriétaire (Alt+F), et `owner` et `group_name` dans
  seeK, donnent le propriétaire et le groupe principal du descripteur de
  sécurité du fichier, par le nom du compte sans le domaine
  (`Administrators:None`). Un compte supprimé depuis apparaît sous son SID,
  comme dans l'Explorateur (`S-1-5-21-…-1001`).
- Configuration dans `%APPDATA%\xylem\config.toml`, historique dans
  `%LOCALAPPDATA%\xylem\`.
- Le terminal intégré (Alt+X) exécute `cmd` (`%COMSPEC%`). Y entrer place
  toujours le shell dans le répertoire de l'arborescence, mais l'arborescence ne
  suit pas les `cd` du shell et `$XY_TAGGED` n'est pas disponible.

Pour Alt+Q dans PowerShell, voir [quitter](quit.md).

## Images

Dans Windows Terminal 1.22 ou plus récent, les images, les pages de PDF, les bandes dessinées et les livres en pages sont dessinés avec les pixels de l'écran, par Sixel : 256 couleurs par image, sur des cellules que le terminal prend pour 10 par 20 pixels et étire à sa police, de sorte qu'une page se lit mais est moins nette que dans Kitty sous Linux. Noctty, un terminal bâti sur le cœur de Ghostty, a le protocole de Kitty, avec toutes les couleurs ; il ne dessine les images qu'avec OpenGL 4.3 (absent de la plupart des machines virtuelles et du Bureau à distance). La console classique, et un terminal sur un ConPTY plus ancien, affichent des demi-blocs. `xy --graphics` affiche ce qu'a répondu le terminal. Voir [Images](viewer.md#images).

## Le menu de l'Explorateur

`explorer-menu.ps1`, à côté de `xy.exe` dans le zip de la version, ajoute
**Open with Xylem** au menu du clic droit de l'Explorateur. Sur un dossier, sur
l'espace vide d'un dossier et sur un lecteur, il ouvre ce dossier comme racine
de l'arborescence ; sur un fichier, son dossier avec le curseur sur le
fichier. Il ne change que votre partie du registre (`HKCU\Software\Classes`)
et n'a donc pas besoin d'administrateur :

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

Sous Windows 11, l'entrée se trouve sous **Afficher plus d'options**.
`-Uninstall` la retire, et `-Path` désigne un `xy.exe` placé ailleurs ; sans
lui, le script prend celui qui est à côté de lui, sinon celui du `PATH`.
Relancez-le après avoir déplacé `xy.exe`.

## Images avec Noctty

Windows Terminal dessine les images, les bandes dessinées et les pages de PDF
par Sixel, avec 256 couleurs par image, et la console classique en demi-blocs
(voir [le visualiseur](viewer.md#images)). [Noctty](https://noctty.com), un
terminal pour Windows construit sur Ghostty, les dessine avec tous leurs
pixels et toutes les couleurs, comme Ghostty sous Linux et macOS. Il n'y
a rien à régler : Xylem demande au terminal ce dont il dispose, et la page
d'informations (`?`) indique, sous Pictures, `the terminal's graphics
(Ghostty, compressed)`.

Scoop installe Noctty sans droits d'administrateur et le met dans le `PATH` :

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

Son zip portable non plus n'a pas besoin d'administrateur ; son installateur,
WinGet et Chocolatey, si.

Noctty ne dessine les images qu'avec OpenGL 4.3. Par le Bureau à distance et
dans une machine virtuelle sans accélération 3D, il passe à Direct3D, qui
dessine le texte mais pas les images : le visualiseur montre alors un cadre
vide. Dans ce cas, mettez **Images dans le visualiseur** (**S** à la page 2
de F12) sur `blocks`.
