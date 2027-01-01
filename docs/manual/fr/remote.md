# Machines distantes (SSH)

Xylem peut afficher les fichiers d'une autre machine, jointe par SSH, sous forme
d'arborescence : seule, ou avec votre machine à côté en [écran
partagé](split.md).

## En ouvrir une

Tapez l'adresse dans `L` ([Log](treespec.md)), ou passez-la à `xy` sur la ligne
de commande :

- `user@host:` — le répertoire personnel ; `user@host:/srv/www` — ce répertoire ;
- `ssh://[user@]host[:port][/path]` — avec un port, ou sans utilisateur (comme
  dans votre `~/.ssh/config`).

Xylem lance votre propre `ssh` ; tout ce que vous utilisez dans un terminal
fonctionne donc de la même manière : `~/.ssh/config` (alias d'hôtes, ports,
ProxyJump), clés, agent et `known_hosts`. Il n'y a rien à installer sur l'autre
machine : Xylem parle SFTP, que tout serveur SSH intègre (Linux, BSD, macOS,
Windows).

Pour revenir sans retaper l'adresse, enregistrez le dossier comme
[signet](bookmarks.md) (Ctrl+F11) et donnez-lui un nom.

## Mots de passe et questions

Lorsque ssh demande quelque chose, la question s'affiche dans le pied de page :

- un **mot de passe** ou la **phrase secrète** d'une clé : saisi à l'aveugle ;
  Enter l'envoie, Esc abandonne la connexion. Xylem le transmet à ssh et ne
  conserve rien.
- un **hôte inconnu** : l'hôte et l'empreinte de sa clé, à vérifier avant de
  répondre `yes` (ssh l'enregistre ensuite dans `known_hosts`, comme
  d'habitude).

`Esc` pendant la connexion annule. Avec une clé et l'agent, rien n'est demandé.

![ssh demandant le mot de passe de deploy@webserver dans le pied de page de Xylem](../../screenshots/remote-password.png)

## Ce qui fonctionne

L'arborescence, la fenêtre de fichiers, [Filespec](filespec.md), Branch,
Showall, le marquage, [la visionneuse](viewer.md), [Ctrl+S et Ctrl+V](search.md),
Autoview, Info (Alt+I), les modes d'affichage (le mode propriétaire affiche les
identifiants numériques d'utilisateur et de groupe envoyés par SFTP),
[Comparer](compare.md) et Ouvrir (`O` télécharge une copie et l'ouvre ici ;
les modifications de cette copie restent ici).

**Copier** rapatrie les fichiers ici, avec leurs permissions et leurs dates (à la
seconde près, telles que SFTP les conserve), mais personne d'autre ici ne peut
les écrire : le groupe et les autres perdent l'écriture. Un serveur Windows
invente ses modes (`-rw----rwx`), ses fichiers arrivent donc en `644`. Avec
l'écran partagé, la fenêtre
de votre machine est proposée comme destination. Alt+C (avec chemins) fonctionne
aussi, avec des chemins partant de la racine de la fenêtre distante.

![Écran partagé : trois sauvegardes marquées sur la machine distante, à gauche, sur le point d'être copiées dans un dossier de cette machine, à droite](../../screenshots/remote.png)

**Renommer** (un fichier, un répertoire, ou les fichiers marqués avec un
masque) et **Créer un répertoire** fonctionnent sur la machine distante comme
ici. Un renommage ne remplace jamais un fichier sans demander ; après un oui,
le serveur le remplace en une seule étape s'il le peut (OpenSSH le peut),
sinon Xylem le dit et garde les deux.

**Copier vers la machine distante** fonctionne aussi : depuis la fenêtre de
cette machine ; écran partagé, la fenêtre distante est la destination
proposée ; ou tapez un chemin de la fenêtre distante, ou son adresse
(`utilisateur@hôte:/srv/www`, dans le dossier sur lequel la fenêtre a été
ouverte). Chaque fichier est écrit dans un fichier temporaire à côté de la
destination, sa taille est vérifiée, il reçoit ses permissions (sans setuid ni
setgid) et sa date, et seulement alors il est mis à sa place ; Esc supprime
le fichier temporaire. Copier au sein de la machine distante fonctionne de la
même façon. Les liens symboliques n'y sont pas recréés, et c'est signalé.

**Déplacer** fonctionne dans tous les sens : d'ici vers la machine distante
et retour (l'original n'est supprimé qu'une fois la copie en place et
vérifiée), et au sein de la machine distante (un renommage là-bas).
**Supprimer**, **Prune** et les mêmes actions dans Usage fonctionnent aussi.
Il n'y a **pas de corbeille** sur une machine distante : la question le dit, et
Oops n'a rien à restaurer. Rien n'est supprimé à travers un lien symbolique :
un lien est supprimé en tant que tel. Prune laisse de côté les autres disques
montés dans la branche, distingués grâce à l'extension `statvfs` d'OpenSSH ;
sur un serveur qui ne l'a pas, Prune est refusé.

**Attributs** prend des permissions en octal (`644`) ou comme `chmod` les
prend (`u+x`), comme une machine Unix, même depuis Windows. Le umask de cette
machine n'est pas connu, si bien que là un changement doit nommer quelqu'un
(`a+x`, jamais `+x`) ; **Nouvelle date** fixe la date, à la seconde. Aucun des
deux ne passe par un lien symbolique. [Doublons](duplicates.md) y fonctionne
aussi.

**Éditer** (`E`) fonctionne aussi : voir [Modifier un fichier sur la machine
distante](#modifier-un-fichier-sur-la-machine-distante). **eXécuter** aussi :
voir [Exécuter une commande sur la machine distante](#exécuter-une-commande-sur-la-machine-distante).
F3 relit un répertoire ; il n'y a pas de rafraîchissement automatique.

**F8** dans une fenêtre distante ouvre une fenêtre sur votre machine (dans le
dossier où Xylem a démarré), afin d'avoir les deux côte à côte.

## Modifier un fichier sur la machine distante

`E` sur un fichier d'une fenêtre distante l'ouvre dans votre éditeur et, quand
l'éditeur se ferme, le fichier sur le serveur est réécrit avec ce que vous avez
enregistré. Le [pas à pas](howto-ssh-edit.md) le montre avec le fichier de
configuration d'un serveur.

### Ce qui se passe

1. Xylem télécharge le fichier. Le pied de page affiche
   `Downloading <name> from <dest>...` (`<dest>` est `user@host`, ou
   `docker:container` pour un conteneur). **Esc** arrête le téléchargement et
   rien ne reste : `Download of <name> cancelled`.
2. Le fichier s'ouvre dans votre éditeur, à partir d'une copie sur cette
   machine, comme le fait `E` ici : [le même éditeur, le même cadre et le même
   thème](execute.md). Un fichier binaire demande un éditeur hexadécimal, comme
   ici.
3. Vous modifiez et enregistrez dans l'éditeur, puis vous le quittez. (Un
   éditeur dans le cadre, `editor_in_frame`, fonctionne de la même façon. Si le
   téléchargement d'un autre fichier se termine pendant qu'un éditeur est ouvert
   dans le cadre, il attend que cet éditeur se ferme.)
4. Xylem relit la copie. Si elle a changé, le pied de page affiche
   `Sending <name> to <dest>...` et le fichier du serveur est réécrit.
5. Xylem relit le fichier sur le serveur et vérifie qu'il contient exactement
   les octets envoyés. Seulement alors le pied de page affiche
   `Saved <name> on <dest>`, la copie est supprimée et la fenêtre montre la
   nouvelle taille et la nouvelle date. Si la visionneuse (`V`) affichait ce
   fichier, elle montre le nouveau texte.

L'éditeur doit **attendre** que vous fermiez le fichier. Les éditeurs de
terminal (`vim`, `nano`, `nvim`, `micro`) le font. Les éditeurs graphiques
rendent la main aussitôt, sauf si on leur dit d'attendre : `code --wait`,
`subl -w`, `gedit -s`. Réglez-le à la page 1 de **F12** (ou dans `$VISUAL`). Si
l'éditeur n'attend pas, Xylem trouve la copie inchangée et affiche
`No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
Rien n'est perdu : la copie a été supprimée, appuyez donc de nouveau sur `E`,
avec l'éditeur réglé pour attendre.

### Le fichier lui-même est réécrit

Xylem ouvre en écriture le fichier existant sur le serveur, le vide et écrit le
nouveau contenu. Il n'écrit jamais un fichier temporaire pour le renommer
ensuite à la place de l'original, comme le fait Copier. Le fichier garde donc ce
qui fait de lui ce fichier : propriétaire, groupe, permissions, étiquette
SELinux et ses liens physiques. C'est pourquoi `/etc/nginx/nginx.conf`, un
fichier que seul root peut lire, reste lisible par les mêmes utilisateurs après
une modification.

Le prix : l'écriture n'est pas atomique. Pendant un instant, le fichier est vide
ou à moitié écrit, et un programme qui le lit à ce moment-là le voit ainsi.
C'est pourquoi l'envoi **ne peut pas être arrêté avec Esc** (l'arrêter
laisserait le fichier coupé), et pourquoi quitter Xylem est refusé pendant
l'envoi : `Sending <name> to <dest>; quit when it is saved`. Un fichier
jusqu'à 1 Mio part en bien moins d'une seconde. Un envoi qui ne se termine pas
(un serveur qui ne répond plus) ne doit pas garder Xylem ouvert : quitter une
seconde fois pendant le même envoi demande donc
`The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?`
**Yes** quitte (Alt+Q vers son répertoire), et le fichier sur le serveur peut
rester coupé ; **No** reste.

### La limite de 1 Mio

Le fichier sur le serveur et la copie modifiée sont tous deux limités à
**1 Mio** (1 048 576 octets). C'est fait pour les fichiers de configuration, les
scripts et les notes, et cela borne le temps pendant lequel un fichier est
ouvert pour réécriture. La limite est fixe : il n'y a pas d'option.

- Un fichier plus gros sur le serveur n'est pas téléchargé :
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`.
- Une copie qui a dépassé 1 Mio dans l'éditeur n'est pas envoyée :
  `The copy is over 1 MiB; not sent. It stays at <copy>`.

### Liens symboliques et autres fichiers

Un lien symbolique est suivi : c'est le fichier vers lequel il pointe qui est
modifié, et le pied de page dit lequel : `Editing <path> on <dest>`. Les autres
noms du même fichier (un lien dans `sites-enabled` vers un fichier de
`sites-available`) aboutissent au même endroit. Le lien lui-même n'est pas
touché.

Un lien qui ne pointe nulle part, un répertoire et tout fichier qui n'est pas un
fichier ordinaire (un périphérique, un socket) sont refusés :
`Cannot edit on <dest>: <reason>`, où la raison peut être
`not a regular file`.

### Quand rien n'est envoyé

Xylem n'envoie rien, et dit pourquoi, quand :

- **La copie est inchangée**, ou vous n'avez pas enregistré :
  `No changes; nothing sent ...` comme ci-dessus.
- **La copie a été supprimée** pendant la modification :
  `The copy was deleted; nothing sent to <dest>`.
- **La copie dépasse 1 Mio**, comme ci-dessus.
- **L'éditeur s'est terminé avec une erreur**, comme le `:cq` de Vim, qui
  signifie « ne pas enregistrer », dans le cadre ou non :
  `The editor exited with <status>; nothing sent. Your copy stays at <copy>`.
- **La copie est vide.** Un fichier vide peut être voulu, ou une erreur ; Xylem
  demande donc : `The copy of <name> is empty. Empty it on <dest>?` Répondre
  non (ou Esc) affiche `Nothing sent to <dest>. Your copy stays at <copy>`.

### Il a changé sur le serveur pendant la modification

Avant d'écrire, Xylem compare ce que le serveur a avec ce qu'il a téléchargé
(par les octets, pas par la date, qu'un serveur peut ne pas mettre à jour). S'ils
diffèrent, quelqu'un ou quelque chose a modifié le fichier entre-temps, et
écrire ferait perdre cette modification. La question est
`<name> changed on <dest> while you edited it. Overwrite it?`, avec deux
choix :

| Choix | Ce qu'il fait |
|---|---|
| Overwrite | écrit votre copie par-dessus ce que le serveur a maintenant |
| Do not send | n'envoie rien : `Not sent. Your copy stays at <copy>` |

Esc équivaut à Do not send. Il n'y a pas de diff. Si vous ne savez pas ce qui a
changé, choisissez Do not send, regardez le fichier du serveur (ouvrez-le avec
`V`), et décidez.

### Quand l'envoi échoue : la copie conservée

Si l'envoi n'aboutit pas, le pied de page affiche
`Not saved on <dest>: <reason>. Your copy stays at <copy>`, et la copie est
conservée, avec ce que vous avez modifié. La raison est ce qu'ont dit le serveur
ou la connexion : `Permission denied`, `No such file`, une connexion coupée.
Ce peut aussi être `the server has other bytes than those sent`, quand la
relecture ne correspond pas ; le fichier sur le serveur est alors dans un état
inconnu, regardez-le donc avant toute autre chose.

Appuyez de nouveau sur `E` sur le même fichier. Xylem demande
`<name> has a copy not sent to <dest>. Send it, or download again?` :

| Choix | Ce qu'il fait |
|---|---|
| Send it | renvoie la copie, sans ouvrir l'éditeur |
| Download again | supprime la copie et télécharge de nouveau le fichier |
| Cancel (ou Esc) | laisse tout tel quel |

Avec « Send it », la comparaison se fait avec le **premier** téléchargement, de
sorte qu'une modification sur le serveur depuis ce moment est détectée : la
question devient
`<name> changed on <dest> since you opened it (a send that failed, or someone else). Overwrite it?`,
avec les deux mêmes choix. Tant que la copie est ouverte dans l'éditeur, `E`
affiche `<name> is open in the editor`. Pendant un autre téléchargement ou
envoi, il affiche `Wait for the remote edit in progress`.

Les copies conservées sont supprimées quand Xylem se termine ; quitter avertit
donc d'abord :
`1 edited copy was not sent to the remote machine and will be lost. Quit anyway?`
(`<n> edited copies were ...` s'il y en a plusieurs). **No** reste ; copiez
celle dont vous avez besoin depuis son chemin, ou envoyez-la avec `E`, puis
quittez. La même question remplace `Quit?` (Alt+Q aussi). Un envoi en cours ne
fait pas l'objet de la question : Xylem ne quittera pas avant qu'il se termine,
sauf si vous quittez deux fois (voir « Le fichier lui-même est réécrit »
ci-dessus).

### Une connexion coupée

Si la connexion a été coupée pendant que l'éditeur était ouvert (un portable mis
en veille, un VPN qui s'est reconnecté), Xylem en ouvre une nouvelle vers la
même adresse avant d'envoyer :
`Connecting to <dest> to send <name>... (Esc cancels)`. Si ssh demande un mot de
passe, la question s'affiche comme d'habitude. **Esc** annule la connexion : le
pied de page affiche `Not saved on <dest>: cancelled. Your copy stays at <copy>`,
et `E` sur le fichier propose de l'envoyer.

### Permissions

L'écriture est faite par l'utilisateur avec lequel vous vous êtes connecté,
comme elle le serait avec `ssh`. Xylem n'utilise jamais `sudo` et ne le demande
jamais. En **root**, tout fonctionne. Avec un autre utilisateur, un fichier que
vous ne pouvez pas écrire est quand même téléchargé et modifié, et le refus
apparaît à l'envoi, avec la copie conservée :
`Not saved on <dest>: Permission denied. Your copy stays at <copy>`. Pour
modifier des fichiers système, connectez-vous avec un utilisateur qui peut les
écrire (`root@host:/etc`).

### La copie et les secrets

La copie se trouve dans un dossier privé de cette exécution de Xylem
(`edit-<n>` dans son répertoire d'exécution, mode `0700`), et le fichier de la
copie a le mode `0600` : les autres utilisateurs de cette machine ne peuvent pas
la lire, même quand le fichier sur le serveur est un `.env` ou une clé. Elle est
supprimée dès que l'envoi est vérifié, ou quand il n'y a rien à envoyer, et toute
copie conservée est supprimée quand Xylem se termine. Le nom de la copie est le
vrai nom du fichier, afin que l'éditeur choisisse la bonne syntaxe ; le serveur
ne décide jamais où va la copie sur cette machine.

### Ouvrir (`O`) n'est pas Éditer

`O` sur une machine distante ouvre une **copie** dans le programme que votre
système utilise pour ce type de fichier. Rien ne repart, quelle que soit la façon
dont vous enregistrez : le message le dit,
`Opened a copy; changes stay here (use E to edit on <dest>)`
(`Opened <n> copies; ...` pour plusieurs fichiers). Utilisez `E` pour modifier
le fichier sur le serveur.

### Conteneurs

`E` dans une fenêtre `docker://` fonctionne de la même façon, par le
`sftp-server` du conteneur. Un fichier qui se trouve dans un dossier monté de
cette machine (`-v`) est réécrit là, et c'est un fichier de cette machine.

### Les messages

| Message | Ce qu'il dit |
|---|---|
| `Downloading <name> from <dest>...` | le fichier est en cours de téléchargement ; Esc l'arrête |
| `Download of <name> cancelled` | vous avez appuyé sur Esc ; rien n'a été gardé |
| `Wait for the remote edit in progress` | un seul téléchargement ou envoi à la fois |
| `<name> is open in the editor` | `E` de nouveau sur un fichier en cours de modification |
| `Editing <path> on <dest>` | le fichier était un lien : voici le vrai chemin |
| `Cannot edit on <dest>: <reason>` | le fichier n'a pas pu être téléchargé ou la copie créée |
| `Too large to edit on the remote machine (over 1 MiB): ...` | le fichier sur le serveur dépasse 1 Mio |
| `No changes; nothing sent (...)` | la copie est telle que téléchargée |
| `The copy was deleted; nothing sent to <dest>` | la copie a disparu |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | la modification a trop grossi |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | l'éditeur a quitté avec une erreur |
| `The copy of <name> is empty. Empty it on <dest>?` | une copie vide fait l'objet d'une question |
| `Nothing sent to <dest>. Your copy stays at <copy>` | vous avez refusé de le vider |
| `Connecting to <dest> to send <name>... (Esc cancels)` | la connexion a été coupée et se refait |
| `Sending <name> to <dest>...` | le fichier est en cours de réécriture ; pas d'Esc |
| `Sending <name> to <dest>; quit when it is saved` | Xylem ne quitte pas pendant un envoi |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | vous quittez de nouveau pendant le même envoi |
| `Saved <name> on <dest>` | réécrit et relu : c'est ce que vous avez enregistré |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | l'envoi a échoué ; la copie est conservée |
| `<name> changed on <dest> while you edited it. Overwrite it?` | le fichier du serveur n'est plus celui téléchargé |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | la même chose, lors d'un renvoi |
| `Not sent. Your copy stays at <copy>` | vous avez choisi Do not send |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | `E` sur un fichier avec une copie conservée |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | `O` sur une machine distante |

## Exécuter une commande sur la machine distante

**X** dans une fenêtre distante demande une ligne, comme ici, et l'exécute **sur
la machine distante**, dans le dossier de la fenêtre, avec l'utilisateur avec
lequel vous vous êtes connecté (root, si vous vous êtes connecté en root). Par
exemple :

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (avec le curseur sur un fichier .service)
chmod 640 %t
```

`%f`, `%t` et `%d` deviennent les chemins de la machine distante, chacun entre
apostrophes, et `%%` un `%`. La ligne s'exécute avec `sh`, pas avec le shell de
connexion. Un nom contenant un octet NUL fait refuser la commande : « A name
with a NUL byte cannot go into a command ». Si le dossier de la fenêtre a
disparu, rien ne s'exécute et le code de sortie est 1.

À la fin, Xylem affiche « Press Enter to return to Xylem », comme avec un `X`
local. Une ligne commençant par `@` reste hors de l'historique, et l'historique
fonctionne comme avant. Le code de sortie 255 par ssh affiche « Command finished
with exit status: 255 (also ssh's own code: the connection may have failed) ».
Ensuite, les fenêtres sur cette machine relisent leurs dossiers.

Une ligne très longue (par exemple `%t` avec plusieurs centaines de fichiers
marqués) peut être refusée par le système avec « Argument list too long » ;
marquez moins de fichiers, ou utilisez un motif sur le serveur.

Sous Linux et macOS, la commande réutilise la connexion déjà ouverte, de sorte
que le mot de passe n'est pas redemandé ; sous Windows, ssh le demande dans le
terminal. Dans une fenêtre `docker://`, la ligne s'exécute dans le conteneur,
avec l'utilisateur d'`exec` (celui de l'adresse, s'il y en a un).

Un serveur Windows est refusé : « eXecute needs a Unix shell on the remote
machine ». Batch, Alt+O et les archives ne sont pas encore disponibles : « Not
yet on a remote machine: archives and Batch come later ».

## Le terminal sur la machine distante

**Alt+X** dans une fenêtre distante ouvre un shell sur cette machine (`ssh -t`),
en démarrant dans le répertoire de la fenêtre ; dans une fenêtre locale, le
shell local, comme avant (chacun continue de tourner pendant que l'autre est à
l'écran). Sous Linux et macOS, le shell distant réutilise la connexion déjà
établie, de sorte que le mot de passe n'est pas redemandé ; sous Windows, ssh le
demande dans le terminal.

![Le shell de la machine distante sous son arborescence, après cd logs : l'arborescence l'a suivi jusqu'à logs](../../screenshots/remote-terminal.png)

L'arborescence suit les `cd` du shell distant lorsque celui-ci signale son
répertoire à l'aide de la séquence OSC 7. Beaucoup de systèmes le font déjà ;
pour bash, ajoutez ceci au `~/.bashrc` **sur la machine distante** :

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

Xylem ne tape jamais rien dans un shell distant (il ne peut pas voir si un
programme y tourne), et Alt+O ainsi que `$XY_TAGGED` sont réservés aux terminaux
locaux. Quitter alors qu'un terminal distant est ouvert demande d'abord
confirmation.

## tmux ou screen lancé à la connexion

Certaines personnes lancent tmux (ou screen) automatiquement lorsqu'elles se
connectent en SSH, depuis le `~/.bashrc` de la machine distante, afin qu'une
coupure de connexion (Wi-Fi instable, VPN qui se reconnecte) n'interrompe pas ce
qui tournait : se reconnecter reprend la même session. Par exemple :

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Dans ce cas, le terminal distant de Xylem s'ouvre lui aussi dans tmux. Tout
fonctionne, sauf que **l'arborescence ne suit pas les `cd` du shell** : tmux
s'interpose entre le shell et Xylem, garde la séquence OSC 7 pour lui et ne la
retransmet pas.

Le shell distant de Xylem démarre avec `XY_TERMINAL=1`, comme le shell local, ce
qui permet à la connexion de les distinguer. Ajouter ce test à la condition
conserve tmux pour vos connexions `ssh` habituelles et l'exclut lorsque Xylem se
connecte :

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Dans Xylem, le shell n'a pas besoin de tmux pour survivre : il continue de
tourner tant que Xylem est ouvert, et si la connexion coupe, la fenêtre distante
tombe avec elle de toute façon.

## Conteneurs (Docker, Podman)

Un conteneur de cette machine s'ouvre de la même façon, sans `sshd` dedans :

- `docker://conteneur` — son répertoire de travail ; `docker://conteneur/app` —
  ce répertoire ; `docker://utilisateur@conteneur/app` — en tant que cet
  utilisateur (`docker exec -u`).

Xylem lance `docker exec` et, dans le conteneur, son propre `sftp-server`, le
même programme qu'utilise un serveur SSH. La plupart des images ne l'ont pas :
installez-le dans le conteneur (`apk add openssh-sftp-server` sous Alpine,
`apt install openssh-sftp-server` sous Debian et Ubuntu, `dnf install
openssh-server` sous Fedora), sinon Xylem indique qu'il manque. L'image doit
avoir `sh` : les images distroless sont donc exclues.

Tout ce qui précède y fonctionne comme sur une machine distante, et **Alt+X**
ouvre un shell dans le conteneur, dans le dossier de la fenêtre. Avec
**Podman**, lancez Xylem avec `XY_DOCKER=podman`. `DOCKER_HOST` et les
contextes docker s'appliquent comme d'habitude.

Xylem ne lance jamais que `docker exec` : il ne démarre, ne modifie et ne
télécharge aucun conteneur. Ce que vous écrivez va dans le conteneur, sauf dans
les dossiers montés depuis cette machine (`-v`) : ce sont des fichiers de cette
machine.

Pour Google Drive, S3 et les autres services de stockage cloud, voir [Stockage
cloud](cloud.md).
