# Informations

- **Info (Alt+I) :** type, taille, permissions, propriétaire et groupe, dates
  (modification, accès et changement d'état), inœud, liens et périphérique du
  fichier ou du répertoire ; pour un lien, sa cible ; pour un répertoire, aussi
  ce qui est lu dedans et dans sa branche.
  Sous Linux, macOS et les BSD, aussi les attributs étendus du fichier, quand il en
  a : d'où un navigateur ou `wget` dit qu'un téléchargement provient
  (`user.xdg.origin.url`), la quarantaine de macOS (`com.apple.quarantine`),
  l'étiquette SELinux, les ACL. C'est du texte écrit par celui qui a créé le
  fichier : une valeur qui n'est pas du texte simple est montrée par ses premiers
  octets en hexadécimal, 64 attributs au plus sont listés, et ceux d'un lien
  symbolique sont les siens, pas ceux du fichier qu'il désigne. Non montrés sur une
  autre machine ni dans une archive.
  Pour un fichier texte, aussi son décompte, sous `TEXT` : l'encodage, les lignes,
  les mots, les caractères et la ligne la plus longue, avec son numéro. Une ligne
  se termine à un saut de ligne (la dernière compte quand elle contient quelque
  chose), un mot est ce qui se tient entre des blancs, et un caractère est un
  point de code, fins de ligne comprises, comme compte `wc -m`. Le fichier est lu
  en entier pour cela, donc un fichier de plus de 32 MiB dit `not counted`, et un
  fichier sur un montage où chaque lecture passe par un réseau (rclone, SMB,
  SSHFS, WebDAV) n'est pas compté.
- **Avail (`A` dans l'arborescence) :** les systèmes de fichiers montés avec
  l'espace total, utilisé, libre et le % utilisé, comme `df`.
- **Statistiques (`?`) :** ce que la fenêtre a lu, la liste, les fichiers
  marqués et le disque (point de montage, espace libre et utilisé) ; en dessous,
  la machine (système et noyau, processeur, durée de fonctionnement, charge,
  mémoire et swap, shell, terminal), le réseau (adresses de chaque interface,
  passerelle et DNS) et Xylem lui-même (version, PID, mémoire, exécutable et
  fichier de configuration). Sur macOS et FreeBSD, la machine est lue avec
  `sysctl` (pas de swap sur FreeBSD).

## Tailles des répertoires (Alt+K)

Affiche à droite de chaque répertoire de l'arborescence la taille (**S**ize,
total en K), le nombre (**C**ount) de fichiers ou le pourcentage
(**P**ercent) ; **N**one désactive l'affichage. Avant de choisir,
**A**ll ou **T**agged compte tous les fichiers ou seulement les fichiers
marqués, et **B**ranch ou **D**irectory additionne toute la branche ou seulement
le répertoire. Les répertoires non encore lus affichent `?`. Chaque fenêtre a
son propre réglage.

**Percent** indique quelle part du répertoire parent occupe chaque branche, avec
une barre : le plus grand répertoire parmi ses frères remplit la barre, et les
autres sont tracés en proportion, de sorte que celui qui prend de la place
ressorte. Sa couleur indique sa part du répertoire parent : jusqu'à 10 % (vert,
dans la plupart des thèmes), jusqu'à 40 % (ambre) ou plus (rouge). Il additionne
toujours des branches entières. Les fichiers du répertoire parent comptent dans
son total ; la somme des parts de ses sous-répertoires peut donc être inférieure
à 100 %. Pour trouver ce qui remplit un disque, lisez d'abord la branche avec
`*` : un répertoire non encore lu compte comme vide. Avec Google Drive ou S3
monté via rclone, c'est ainsi que l'on trouve ce qui les remplit : voir
[Stockage cloud](cloud.md). Pour un disque entier, la [vue d'utilisation du
disque](usage.md) (Alt+U) va plus loin : fichiers et dossiers ensemble, espace
sur le disque, liens physiques comptés une seule fois.
