# Guide en français

iMwassage montre tes messages iMessage dans un navigateur, depuis ton propre serveur. Une petite app sur ton Mac envoie une copie. Rien ne peut être écrit depuis la page, et ton Mac n'est jamais modifié.

Il te faut une machine qui reste allumée (petit serveur, NAS, vieux PC) et un Mac avec macOS 14 ou plus récent.

## 1. Installer le serveur

Choisis **une** des deux façons.

### Avec Docker

C'est le plus simple. Il faut [Docker](https://docs.docker.com/engine/install/) avec Compose.

```sh
mkdir imwassage && cd imwassage
curl -O https://raw.githubusercontent.com/dogmwa/iMwassage/main/compose.yaml
docker compose up -d
docker compose logs imwassage
```

La dernière commande affiche le code de départ : `setup code: ABCD-2345`.

### Sans Docker

Le serveur est un seul fichier. Il n'a besoin de rien d'autre.

```sh
curl -LO https://github.com/dogmwa/iMwassage/releases/latest/download/imwassage-linux-$(uname -m).tar.gz
tar xzf imwassage-linux-$(uname -m).tar.gz
sudo install -m 755 imwassage /usr/local/bin/
sudo install -m 644 imwassage.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now imwassage
sudo journalctl -u imwassage -o cat | grep "setup code"
```

La dernière commande affiche le code de départ.

## 2. Créer ton compte

Ouvre `http://<adresse du serveur>:8080`, entre le code, puis choisis un identifiant et un mot de passe. Ce premier compte est celui de l'administrateur.

Code perdu avant d'avoir créé le compte ? Redémarre le serveur, il en affiche un nouveau.

## 3. Connecter ton Mac

1. Télécharge `iMwassage.dmg` dans la [dernière version](https://github.com/dogmwa/iMwassage/releases/latest), ouvre-le et glisse l'app dans Applications.
2. Ouvre l'app. macOS refuse la première fois, car elle n'est pas passée par Apple. Va dans Réglages Système, Confidentialité et sécurité, descends, puis clique sur « Ouvrir quand même ».
3. Sur la page, ouvre **Réglages**, puis **Connecter un Mac**. Un code s'affiche.
4. Dans l'app, entre l'adresse du serveur et ce code.
5. Autorise l'**Accès complet au disque** : c'est là que macOS range les messages. Autorise aussi les **Contacts** pour voir les noms.

L'app reste dans la barre des menus et envoie les nouveaux messages en quelques secondes. Le premier envoi peut être long si tu as beaucoup de photos.

Des photos manquent ? Elles sont sûrement encore dans iCloud. Elles partent dès que le Mac les a téléchargées.

## 4. Ouvrir la page depuis l'extérieur

N'ouvre pas le port 8080 sur internet. Mets d'abord le serveur derrière du HTTPS. Avec Caddy, trois lignes suffisent :

```caddyfile
messages.example.com {
	reverse_proxy 127.0.0.1:8080
}
```

nginx, Traefik et les tunnels sont expliqués dans [HTTPS](https.md) (en anglais).

**Une autre page de connexion est placée devant** (Pangolin, Cloudflare Access, Authelia) ? L'app du Mac ne sait pas la remplir. Crée un jeton dans ce service, puis ajoute ses en-têtes dans l'app avec **Ajouter un en-tête…**.

## 5. Au quotidien

**Mettre à jour**

```sh
docker compose pull && docker compose up -d
```

Sans Docker, retélécharge le fichier comme à l'étape 1, puis :

```sh
sudo install -m 755 imwassage /usr/local/bin/ && sudo systemctl restart imwassage
```

L'app du Mac se met ensuite à jour toute seule, en quelques heures. Elle prend la nouvelle version sur ton serveur et vérifie sa signature avant de l'installer. Pour choisir toi-même le moment, coupe « Mises à jour automatiques » dans sa fenêtre. Si tu viens de la 0.3 ou d'avant, installe cette version une fois à la main.

**Sur ton téléphone.** Ouvre la page dans Safari, touche Partager, puis « Sur l'écran d'accueil ». iMwassage a maintenant son icône et s'ouvre en plein écran. Connecte-toi une fois. Les notifications s'activent ensuite dans **Réglages**, **Cet appareil**. Il faut du HTTPS. Si cet iPhone reçoit déjà tes messages, tu les verras deux fois : c'est surtout utile sur un PC ou un Android.

**Chercher.** Touche le champ de recherche : des filtres apparaissent (photos, liens, personne, dates). Les accents et les majuscules ne comptent pas. Un résultat ouvre la conversation au bon endroit. Pour aller à un jour précis, clique sur le nom en haut de la conversation, puis **Aller à une date…**.

**Sauvegarder depuis la page.** **Réglages**, **Sauvegarde chiffrée…**, choisis un mot de passe de 12 caractères ou plus. Sans lui, personne ne peut ouvrir le fichier, pas même toi. Pour le remettre, arrête le serveur :

```sh
docker compose stop
docker compose run --rm -v "$PWD":/in:ro imwassage restore /in/<fichier> <identifiant>
docker compose start
```

Sans Docker :

```sh
sudo systemctl stop imwassage
sudo IMWASSAGE_DATA=/var/lib/imwassage imwassage restore <fichier> <identifiant>
sudo systemctl start imwassage
```

Ce que le compte contenait avant est mis de côté, rien n'est effacé.

**Sauvegarder tout le serveur.** Arrête le serveur pendant la copie.

```sh
docker compose stop
docker run --rm -v imwassage_data:/data:ro -v "$PWD":/to alpine tar czf /to/imwassage-backup.tar.gz -C /data .
docker compose start
```

Sans Docker :

```sh
sudo systemctl stop imwassage
sudo tar czf imwassage-backup.tar.gz -C /var/lib/imwassage/ .
sudo systemctl start imwassage
```

Cette sauvegarde contient tous tes messages, lisibles par quiconque l'ouvre. Range-la en lieu sûr.

**Mot de passe oublié.** Si un serveur mail est réglé, utilise « Mot de passe oublié ? » sur la page. Sinon :

```sh
docker compose exec imwassage imwassage reset <identifiant>
```

Sans Docker :

```sh
sudo systemctl stop imwassage
sudo IMWASSAGE_DATA=/var/lib/imwassage imwassage reset <identifiant>
sudo systemctl start imwassage
```

La commande donne une fin d'adresse, comme `/#ticket=ABCD-2345`. Ajoute-la à l'adresse de ta page et choisis un nouveau mot de passe.

**Inviter quelqu'un.** **Réglages**, **Comptes**, **Inviter quelqu'un**. Chaque personne a ses propres messages. Mais celui qui tient le serveur peut lire les fichiers : dis-le à tes invités.

**Se connecter avec Pocket ID, Authentik, Authelia…** Ouvre **Réglages**, **Authentification unique**. Copie l'adresse de retour affichée et crée un client avec elle dans ton service. Entre ensuite l'adresse du service, l'identifiant client et le secret. Un bouton « Continuer avec… » apparaît sur la page de connexion. Il marche pour les comptes qui ont le même e-mail vérifié, et pour les personnes invitées. Les autres restent dehors.

**Exporter en PDF.** Clique sur le nom en haut d'une conversation, puis sur **Exporter en PDF…**.

Pour les problèmes et la désinstallation, voir [Look after it](maintain.md) (en anglais).
