# Modifier un fichier de configuration sur un serveur

Ce pas à pas modifie `/etc/nginx/nginx.conf` sur `root@webserver` depuis cette
machine, dans votre propre éditeur, et vérifie le résultat sur le serveur.

## Étapes

1. Appuyez sur `L`, tapez `root@webserver:/etc/nginx` et appuyez sur Enter. La
   fenêtre montre ce répertoire du serveur. (Si ssh demande un mot de passe, la
   question s'affiche dans le pied de page.)
2. Placez le curseur sur `nginx.conf` et appuyez sur `E`. Le pied de page
   affiche `Downloading nginx.conf from root@webserver...`.
3. Votre éditeur s'ouvre sur une copie du fichier. Modifiez et enregistrez, puis
   quittez l'éditeur.
4. Lisez le pied de page : `Saved nginx.conf on root@webserver`. Le fichier sur
   le serveur a été réécrit et relu, et il contient exactement ce que vous avez
   enregistré.
5. Testez la nouvelle configuration sur le serveur : appuyez sur `X` et tapez
   `nginx -t && systemctl reload nginx`. La ligne s'exécute sur le serveur, dans
   le dossier de la fenêtre, et le rechargement n'a lieu que si le test réussit.
   (Alt+X y ouvre plutôt un shell, pour plus d'une ligne ; Alt+X à nouveau vous
   ramène.)

Xylem ne recharge ni ne redémarre jamais rien : il ne fait qu'écrire le fichier.

## Avant de commencer

- L'éditeur doit **attendre** que vous fermiez le fichier. Les éditeurs de
  terminal le font. Pour un éditeur graphique, réglez `code --wait`, `subl -w`
  ou `gedit -s` à la page 1 de **F12**. S'il n'attend pas, le pied de page
  affiche
  `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
- L'utilisateur de l'adresse est celui qui écrit. Utilisez `root@` (ou un
  utilisateur qui peut écrire le fichier) : Xylem n'utilise jamais `sudo`.
- Le fichier est limité à 1 Mio.

## Quand le résultat diffère de vos attentes

- **`Not saved on root@webserver: ... Your copy stays at <copy>`.** L'écriture
  a échoué (une permission, un disque plein, une connexion coupée) et le fichier
  sur le serveur n'a pas été modifié, ou peut être incomplet si le message dit
  que la relecture différait : regardez-le. Votre modification est dans la
  copie. Corrigez la cause et appuyez sur `E` sur le même fichier : Xylem
  demande `Send it, or download again?`. Choisissez **Send it**. Les copies
  sont supprimées quand Xylem se termine, quitter demande donc d'abord
  (`1 edited copy was not sent ... Quit anyway?`) : répondez No et copiez le
  fichier ailleurs, ou envoyez-le, avant de quitter.
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`**
  Quelqu'un (ou un programme) a modifié le fichier entre-temps. **Do not send**
  garde votre copie et laisse le fichier du serveur tel quel ; regardez le
  fichier du serveur avec `V` et fusionnez à la main. **Overwrite** le remplace
  par le vôtre.
- **`Too large to edit ...`.** Le fichier dépasse 1 Mio. Copiez-le ici,
  modifiez-le et recopiez-le là-bas.
- **`The editor exited with ...; nothing sent`.** L'éditeur a quitté avec une
  erreur (le `:cq` de Vim), ce que Xylem prend pour « ne pas enregistrer », dans
  le cadre ou non.
- **`Sending ...; quit when it is saved`.** Quitter attend la fin de l'envoi. Si
  le serveur ne répond plus, quittez de nouveau : Xylem demande
  `The send of ... has not finished; quitting now may leave it cut on the server. Quit anyway?`,
  et Yes quitte, en laissant peut-être le fichier coupé sur le serveur :
  regardez-le.
- **Le fichier est un lien** (`sites-enabled/x` qui pointe vers
  `sites-available/x`). C'est la cible qui est modifiée, et le pied de page
  affiche `Editing <path> on root@webserver`.
- **La connexion a été coupée pendant la modification.** Xylem se reconnecte
  avant d'envoyer (Esc annule, et la copie reste).

Voir aussi : [machines distantes](remote.md#modifier-un-fichier-sur-la-machine-distante),
[Éditer](execute.md), [exécuter une commande sur le serveur](remote.md#exécuter-une-commande-sur-la-machine-distante),
[copier des fichiers par SSH](howto-ssh-copy.md).
