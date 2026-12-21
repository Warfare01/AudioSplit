# AudioSplit — routage audio par application pour Windows 11

AudioSplit est une application de bureau Windows (Rust, interface native
`eframe` / `egui`, icône de zone de notification `tray-icon`) qui envoie le son
et le micro de **chaque application** vers l'appareil de votre choix, règle le
**volume de chaque application** et de chaque sortie, et mémorise vos
combinaisons dans des **profils**.

Exemple : le navigateur sur les écouteurs, le jeu sur le casque, et le micro du
casque pour le jeu.

![Icône AudioSplit](assets/icon.png)

> **Onglets d'un navigateur** : Windows ne sait pas séparer les onglets d'un
> même navigateur. Utilisez **deux navigateurs** (astuce ci-dessous) ou
> l'**extension Chromium** optionnelle fournie dans `extension/`.

---

## Sommaire

1. [Fonctionnalités](#fonctionnalités)
2. [Prérequis](#prérequis)
3. [Installation avec l'installateur](#installation-avec-linstallateur-windows)
4. [Compilation](#compilation)
5. [Lancement](#lancement)
6. [Utilisation](#utilisation)
7. [La limite des onglets et l'astuce des deux navigateurs](#la-limite-des-onglets-et-lastuce-des-deux-navigateurs)
8. [Extension Chromium (phase 2, optionnelle)](#extension-chromium-phase-2-optionnelle)
9. [Où sont enregistrés les réglages](#où-sont-enregistrés-les-réglages)
10. [Limites connues](#limites-connues)
11. [Messages d'erreur et dépannage](#messages-derreur-et-dépannage)
12. [Architecture du projet](#architecture-du-projet)
13. [Tests et diagnostic](#tests-et-diagnostic)
14. [Licence](#licence)

---

## Fonctionnalités

- **Appareils** : liste des sorties (casque, écouteurs, haut-parleurs…) et des
  entrées (micros) actives, avec choix de la **sortie par défaut** et de
  **l'entrée par défaut** de Windows.
- **Volume des sorties** : pour chaque sortie active (casque, écouteurs,
  haut-parleurs…), un curseur de volume (0 à 100 %) et un bouton pour couper le
  son. C'est le volume général de l'appareil dans Windows ; il reste actif
  quand AudioSplit est fermé.
- **Volume des applications** : pour chaque application qui joue du son, un
  curseur de volume (0 à 100 %) et un bouton muet, dans le tableau de bord et
  dans le panneau rapide. C'est le même réglage que le volume par application
  du mélangeur de volume de Windows 11.
- **Applications** : liste toutes les applications ouvertes (fenêtre visible),
  même sans son en cours, ainsi que celles qui jouent ou enregistrent du son
  en arrière-plan, avec leur **icône** et leur **nom** (extraits de
  l'exécutable). Le focus n'a pas d'importance : toutes les applications
  ouvertes sont listées, pas seulement celle au premier plan. Un choix de
  sortie ou de micro sur une application silencieuse est retenu et appliqué
  dès qu'elle joue du son ou utilise le micro.
- **Routage de sortie** : pour chaque application, choisir la sortie audio. Le
  réglage s'applique immédiatement. À la fermeture complète d'AudioSplit (menu
  « Quitter AudioSplit » ou fermeture sans zone de notification), les
  applications reviennent à la sortie par défaut de Windows et les appareils
  par défaut qu'AudioSplit avait changés sont rétablis : aucun routage ne reste
  appliqué une fois l'application fermée (les volumes restent ceux de Windows).
  Un profil actif est réappliqué au lancement suivant.
- **Choix du micro** : pour chaque application, choisir le micro qu'elle
  utilise. Même comportement : immédiat, puis remis au micro par défaut à la
  fermeture.
- **Profils** : enregistrer les réglages actuels sous un nom (par exemple
  « Jeu + navigateur »), les appliquer, les réappliquer ou les supprimer en un
  clic. Un profil actif s'applique aux applications ouvertes et à chaque
  application listée qui démarre ensuite.
- **Panneau rapide** : un panneau étroit collé au bord droit de l'écran,
  toujours au premier plan, s'affiche et se masque avec le raccourci clavier
  global **Ctrl + Num 9 + Num 8** (pavé numérique) ou le bouton « Panneau
  rapide ». Ses sections sont, de haut en bas : le volume des sorties, les
  appareils par défaut, la sortie, le micro et le volume de chaque application,
  les profils (enregistrer, appliquer, supprimer) et une carte compacte pour le
  raccourci. Le menu de la fenêtre principale (barre latérale) affiche aussi le
  raccourci et permet de le changer, par exemple pour Ctrl + Alt + P si vous
  n'avez pas de pavé numérique.
- **Paramètres** : un onglet pour choisir le thème (**Clair**, **Sombre** ou
  **Système**, qui suit le mode clair/sombre de Windows), lancer AudioSplit à
  l'ouverture de Windows, choisir si fermer la fenêtre laisse l'application
  dans la zone de notification, changer le raccourci du panneau et ouvrir le
  dossier des réglages. Le panneau rapide suit le thème choisi.
- **Tableau de bord** : une seule fenêtre, chaque application avec ses deux
  menus (sortie et entrée), une page Profils, une page Aide et une page
  Paramètres.
- **Zone de notification** : par défaut, fermer la fenêtre ne quitte pas
  l'application ; elle continue de router le son et d'appliquer le profil
  actif. Ce comportement se change dans l'onglet Paramètres.
- **Instance unique** : une seule copie d'AudioSplit tourne à la fois. Relancer
  l'application ramène la fenêtre existante au premier plan (même si elle est
  masquée dans la zone de notification) et s'arrête, sans créer un second fil
  audio ni une seconde icône de notification.
- **Sans droits administrateur**, sans compte, sans réseau. Un **installateur Windows** est fourni (choix du dossier d'installation) ; l'exécutable seul fonctionne aussi, sans installation.
- **Mémoire maîtrisée** : l'interface n'est réveillée que lorsque l'état audio change réellement et les messages éphémères ne la réveillent qu'à leur expiration. En mode Système, un fil de fond lit le thème de Windows et ne réveille l'interface que s'il change. Après 5 secondes sans interaction (ou fenêtre masquée dans la zone de notification), la mémoire résidente est libérée : le Gestionnaire des tâches affiche environ 1 à 2 Mo au repos, quel que soit le thème choisi, au lieu d'une trentaine de mégaoctets pour l'ancienne version endormie. Une nouvelle interaction recharge les pages libérées à la demande. La taille réservée (mémoire virtuelle validée) reste pour l'essentiel celle du pilote graphique OpenGL, comme pour toute application `egui`.

---

## Prérequis

- **Windows 11** (build 22000 ou plus récent). Le routage par application
  utilise une fonction de Windows 11 ; sous Windows 10, seuls les appareils
  par défaut restent modifiables.
- **Rust** (édition 2024, toolchain stable `x86_64-pc-windows-msvc`).
- **Visual Studio Build Tools** (ou Visual Studio) avec la charge de travail
  « Développement Desktop en C++ » pour l'éditeur de liens MSVC.

Aucun autre outil n'est nécessaire pour utiliser AudioSplit : l'interface, les
icônes et la logique tiennent dans un seul exécutable.

Pour construire l'installateur, il faut aussi **NSIS 3**
(<https://nsis.sourceforge.io/>), avec la langue française (incluse par défaut).

---

## Installation avec l'installateur (Windows)

L'installateur `AudioSplit-2.4.0-setup.exe` se trouve :

- dans les **fichiers joints (assets)** de la version 2.4.0 sur la page des
  versions publiées (Releases) de GitHub ;
- dans le dossier [`dist/`](dist/) du dépôt (lien de téléchargement direct :
  <https://github.com/Warfare01/AudioSplit/raw/main/dist/AudioSplit-2.4.0-setup.exe>) ;
- ou dans `dist\` après `installer\build.ps1` (voir ci-dessous).

Il installe AudioSplit pour l'utilisateur courant, **sans droits
administrateur**, et laisse choisir le dossier d'installation :

1. Lancez `AudioSplit-2.4.0-setup.exe`.
2. Lisez et acceptez la licence GNU GPL v3.
3. Choisissez le **dossier d'installation** : par défaut
   `%LOCALAPPDATA%\Programs\AudioSplit`. Le bouton **Parcourir…** permet de
   choisir un autre dossier ou un autre disque accessible en écriture (par
   exemple `D:\Programmes\AudioSplit`). Le dossier choisi est proposé à nouveau
   lors d'une réinstallation ou mise à jour. Si le dossier n'est pas accessible
   en écriture (par exemple `C:\Program Files` sans droits administrateur),
   l'installateur l'indique et reste sur la page pour en choisir un autre.
4. Cochez ou décochez **« Raccourci sur le Bureau »**, puis cliquez sur
   **Installer**.
5. À la fin, cochez « Lancer AudioSplit maintenant » si vous le souhaitez.

L'installateur crée :

- `audiosplit.exe`, `LICENSE`, `README.md` et `uninstall.exe` dans le dossier
  choisi ;
- un raccourci **AudioSplit** dans le menu Démarrer, avec « Lire le README » et
  « Désinstaller AudioSplit » ;
- une entrée **AudioSplit** dans **Paramètres > Applications > Applications
  installées**, qui permet aussi de désinstaller ;
- un raccourci sur le Bureau (optionnel).

**Désinstaller** : Paramètres > Applications > AudioSplit > Désinstaller, ou le
raccourci « Désinstaller AudioSplit » du menu Démarrer. La désinstallation
arrête AudioSplit s'il est ouvert, retire les fichiers installés et les
raccourcis, puis demande si vous voulez aussi supprimer vos profils
(`%APPDATA%\AudioSplit`). Répondre « Non » conserve vos profils. Si vous avez
choisi un dossier qui contient d'autres fichiers, seuls les fichiers installés
sont supprimés : le dossier et vos fichiers personnels restent en place. En
mode silencieux (`uninstall.exe /S`), les profils sont conservés.

Installation silencieuse dans un dossier choisi (scripts) :

```powershell
.\AudioSplit-2.4.0-setup.exe /S /D=D:\Programmes\AudioSplit
```

(`/D=` doit être le dernier argument, sans guillemets, même si le chemin
contient des espaces.) Si le dossier n'est pas accessible en écriture,
l'installation silencieuse s'arrête avant toute écriture avec le **code de
sortie 2** et ne crée ni raccourci ni entrée dans le registre.

Mettre à jour : relancez simplement le nouvel installateur ; il remplace les
fichiers dans le dossier existant et conserve les profils. Les profils et les
réglages d'AudioSplit ne sont jamais touchés par une réinstallation.

---

## Compilation

Dans le dossier du projet :

```powershell
cargo build --release
```

L'exécutable est produit dans `target\release\audiosplit.exe`. Il embarque
l'icône, les informations de version et les ressources Windows
(`assets/icon.ico` + `build.rs`).

Commandes utiles :

```powershell
cargo test                    # tests unitaires (configuration, profils, routage)
cargo run --example make_icon # régénère assets/icon.ico et assets/icon.png
```

L'icône est dessinée par code (`src/icon.rs`) : `assets/icon.ico` est déjà
fourni, `make_icon` ne sert que pour la modifier. Le même dessin sert pour
l'exécutable, les raccourcis, la barre des tâches, la zone de notification et
l'installateur.

### Construire l'installateur

Prérequis supplémentaire : NSIS 3 (avec la langue française).

Depuis PowerShell, à la racine du projet :

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

Le script compile la version publiée puis lance NSIS. Le fichier produit est
`dist\AudioSplit-2.4.0-setup.exe`. Pour lancer NSIS directement (version publiée
déjà compilée) :

```powershell
makensis installer\audiosplit.nsi
```

Le script de l'installateur est `installer\audiosplit.nsi`. Le numéro de
version est dans `!define APP_VERSION` : gardez-le aligné avec `Cargo.toml` et
`build.rs` (`build.ps1` refuse de compiler si `Cargo.toml` et le script NSIS ne
portent pas la même version).

---

## Lancement

Après installation : raccourci **AudioSplit** du menu Démarrer ou du Bureau.
Sans installation (version portable) : double-cliquez sur
`target\release\audiosplit.exe` ou sur `dist\...` selon l'endroit où vous
l'avez copié. Un terminal n'est pas nécessaire. Aucun droit administrateur
n'est demandé.

Options en ligne de commande :

| Option | Effet |
| --- | --- |
| *(aucune)* | Ouvre l'interface graphique. |
| `--diagnostic` (ou `--diag`) | Affiche dans la console l'état audio : build Windows, disponibilité du routage, raccourci du panneau rapide, thème, lancement avec Windows, appareils (avec leur volume pour les sorties), applications ouvertes ou actives, leurs routages et leur volume. Ne modifie rien. |
| `--version` (ou `-V`) | Affiche le numéro de version. |

Pour lancer AudioSplit à l'ouverture de Windows, activez l'option dans
l'onglet **Paramètres** (aucun raccourci à créer à la main).

---

## Utilisation

### Tableau de bord

1. **Appareils par défaut de Windows** : choisissez la sortie par défaut (son
   système, jeux, musique) et l'entrée par défaut (micro des appels). Les
   applications sans réglage dédié utilisent ces appareils.
2. **Volume des sorties** : chaque sortie active (casque, écouteurs,
   haut-parleurs…) a son curseur de volume (0 à 100 %) et son bouton muet
   (haut-parleur barré). Le réglage est immédiat et identique au volume général
   de l'appareil dans Windows ; Windows le garde même quand AudioSplit est
   fermé. Un appareil sans réglage de volume affiche « Volume non réglable sur
   cet appareil ».
3. **Applications** : chaque application ouverte (fenêtre visible) apparaît
   avec son icône, son nom, deux menus et son volume ; une application audio
   sans fenêtre (icône dans la zone de notification) apparaît quand elle joue
   ou enregistre du son :
   - **Sortie (son)** : « Par défaut (sortie Windows) » ou une sortie précise.
   - **Entrée (micro)** : « Par défaut (micro Windows) » ou un micro précis.
   - **Volume de l'application** : curseur 0 à 100 % et bouton muet, sous le
     nom de l'application (pour celles qui jouent du son). C'est le volume de
     cette application dans Windows : les autres applications ne changent pas.
     Une application ouverte qui ne joue pas de son (ou qui ne fait
     qu'enregistrer) affiche « Volume réglable quand l'application joue du
     son ».
   - Le point bleu signale « Son en cours », le point turquoise « Micro actif ».
   - **« Actualiser »** (ou Ctrl+R) relit immédiatement la liste ; elle se met
     aussi à jour toute seule environ toutes les secondes.
4. Le choix est appliqué tout de suite. **La plupart des applications
   basculent immédiatement** ; certaines gardent leur flux audio ouvert : si le
   son reste sur l'ancien appareil, mettez la lecture **en pause puis
   relancez-la** (inutile de redémarrer l'application).
5. Choisir « Par défaut » efface le réglage mémorisé pour cette application :
   elle suit de nouveau les appareils par défaut de Windows.

À la fermeture complète d'AudioSplit (menu « Quitter AudioSplit » ou fermeture
de la fenêtre sans zone de notification), ses réglages de routage ne restent
pas appliqués : les routages par application sont retirés, les applications
suivent de nouveau les appareils par défaut et les appareils par défaut
qu'AudioSplit avait changés sont rétablis. Les volumes restent ceux de Windows.
Les profils enregistrés restent dans `config.toml` ; un profil actif est
réappliqué au lancement suivant (ses appareils par défaut et ses applications).

Toutes les applications ouvertes sont listées, pas seulement celle qui a le
focus. Une application sans fenêtre visible (icône dans la zone de
notification, service en arrière-plan) ou une application du Store hébergée
par « Cadre d'application Windows » (Calculatrice, Photos…) apparaît dès
qu'elle joue ou enregistre du son. Une application ouverte mais silencieuse
peut recevoir sa sortie et son micro : le choix est retenu (mention « Routage
en attente »), les menus affichent le choix et Windows l'applique dès qu'elle
joue du son (ou utilise le micro pour l'entrée).

### Panneau rapide et raccourci clavier

- **Afficher ou masquer** : maintenez **Ctrl**, puis appuyez sur **9** et **8**
  du pavé numérique (raccourci par défaut : `Ctrl + Num 9 + Num 8`). Le panneau
  apparaît collé au bord droit de l'écran principal, par-dessus les autres
  fenêtres ; refaites le raccourci pour le masquer. Le bouton **« Panneau
  rapide »** de la barre du haut de la fenêtre principale fait la même chose.
- **Sans pavé numérique** : le bloc **« Raccourci du panneau »** du menu (barre
  latérale de la fenêtre principale) montre le raccourci actuel et permet d'en
  choisir un autre. On le retrouve aussi dans la carte compacte en bas du
  panneau rapide.
- Le raccourci fonctionne aussi quand la fenêtre principale est masquée dans la
  zone de notification. Il n'empêche aucune touche d'arriver aux autres
  applications. Il n'agit que tant qu'AudioSplit est lancé.
- Le panneau contient, de haut en bas : **Volume des sorties** (curseur et
  muet), **Appareils par défaut**, **Applications** (sortie, micro et volume de
  chaque application), **Profils** (enregistrer, appliquer, réappliquer,
  supprimer, désactiver), la carte compacte **Raccourci du panneau** et le
  bouton **« Ouvrir AudioSplit »**. La croix **✕** ferme le panneau.
- **Changer le raccourci** : bloc « Raccourci du panneau » du menu, onglet
  **Paramètres**, ou carte en bas du panneau rapide, bouton **Changer** ;
  maintenez les touches du nouveau raccourci (par exemple Ctrl + Alt + P) puis
  relâchez-les. **Échap** ou **Annuler** annule. Règles : au moins **Ctrl**,
  **Alt** ou la **touche Windows** ; de 1 à 4 touches ; Échap est réservé ;
  Ctrl + Alt + Suppr est réservé par Windows. Le bouton **« Par défaut »**
  remet Ctrl + Num 9 + Num 8. Le nouveau raccourci est enregistré dans
  `config.toml` et actif immédiatement.
- Si Windows refuse le raccourci global, un message le signale au démarrage ;
  le panneau reste accessible par le bouton « Panneau rapide ».

### Profils

Page **Profils** (ou carte **Profils** du panneau rapide) :

- **Enregistrer** : saisissez un nom (par exemple « Jeu + navigateur ») puis
  cliquez sur **Enregistrer le profil** (ou touche Entrée). Le profil mémorise
  la sortie et le micro par défaut de Windows, ainsi que la sortie et le micro
  de chaque application détectée à cet instant. Les applications sans réglage
  dédié sont enregistrées comme « par défaut ». Les volumes (sorties et
  applications) ne sont pas enregistrés dans le profil : chaque appareil et
  chaque application gardent leur volume Windows.
- **Appliquer** : un clic applique le profil. Il devient **actif** (bordure
  violette, pastille « Actif », rappel dans la barre latérale et en haut).
  - Les applications du profil déjà ouvertes sont réglées immédiatement ; si
    l'une est ouverte sans son, son réglage est mis en attente et s'applique
    dès qu'elle joue du son (ou utilise le micro).
  - Les applications du profil qui démarrent plus tard sont réglées dès leur
    première session audio.
  - Un message indique le nombre d'applications configurées et, le cas
    échéant, celles « en attente de démarrage » ou les réglages « en attente
    de lecture ».
- **Réappliquer** : relance l'application du profil (utile après un
  débranchement).
- **Désactiver** (en haut ou via « Désactiver » dans la barre supérieure) : le
  profil reste enregistré mais ne s'applique plus automatiquement.
- **Modifier un réglage à la main** (sortie ou micro d'une application) alors
  qu'un profil est actif **désactive ce profil** : un message le signale.
- **Supprimer** : demande une confirmation (« Supprimer le profil … ? »,
  boutons Annuler / Supprimer). Les applications gardent leur routage actuel.

Les profils sont stockés dans `%APPDATA%\AudioSplit\config.toml`.

### Zone de notification

- Par défaut, le bouton **Fermer (×)** de la fenêtre **masque** AudioSplit :
  l'application reste dans la zone de notification et continue de router le son
  et d'appliquer le profil actif. L'option se change dans l'onglet
  **Paramètres** ; désactivée, fermer la fenêtre quitte complètement
  l'application.
- **Clic gauche** sur l'icône : rouvre la fenêtre.
- **Clic droit** : menu « Ouvrir AudioSplit » et « Quitter AudioSplit ».
- « Quitter » arrête complètement l'application : les routages par application
  sont retirés et les appareils par défaut changés par AudioSplit sont
  rétablis. Les profils et les réglages d'AudioSplit restent enregistrés dans
  `config.toml` ; un profil actif est réappliqué au lancement suivant.

### Paramètres

Page **Paramètres** (menu de gauche) :

- **Apparence** : trois thèmes au choix, appliqués immédiatement à toute
  l'interface, panneau rapide compris :
  - **Clair** : fonds clairs et texte foncé (thème par défaut) ;
  - **Sombre** : fonds foncés et texte clair ;
  - **Système** : AudioSplit suit le mode clair ou sombre de Windows
    (Paramètres > Personnalisation > Couleurs) et le change tout seul quand
    Windows change. Le thème choisi est enregistré dans `config.toml`
    (`theme = "light"`, `"dark"` ou `"system"`).
- **Démarrage avec Windows** : l'interrupteur « Lancer AudioSplit à l'ouverture
  de Windows » ajoute (ou retire) la valeur `AudioSplit` dans la clé du
  registre de l'utilisateur courant
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Aucun droit
  administrateur n'est demandé. Windows peut désactiver ce lancement dans le
  Gestionnaire des tâches, onglet « Applications au démarrage ». Si vous
  déplacez l'application, désactivez puis réactivez l'option pour enregistrer
  le nouveau chemin (un message le signale).
- **Fenêtre et zone de notification** : l'interrupteur « Fermer la fenêtre
  laisse AudioSplit actif dans la zone de notification » (activé par défaut).
  Désactivé, le bouton × quitte complètement AudioSplit : le raccourci du
  panneau s'arrête, les routages par application sont retirés et les appareils
  par défaut changés par AudioSplit sont rétablis. Option enregistrée dans
  `config.toml` (`close_to_tray = false`).
- **Raccourci du panneau rapide** : affiche le raccourci actuel, avec les
  boutons **Changer** et **Par défaut** (même réglage que le bloc du menu et la
  carte du panneau rapide).
- **Fichier de réglages** : affiche le chemin de `config.toml`, le nombre de
  profils enregistrés et le bouton **Ouvrir le dossier** (ouvre le dossier
  `%APPDATA%\AudioSplit` dans l'Explorateur Windows).

### Raccourcis

| Raccourci | Action |
| --- | --- |
| Ctrl+R | Actualiser la liste des appareils et des applications. |
| Ctrl + Num 9 + Num 8 (pavé numérique) | Afficher ou masquer le panneau rapide. Raccourci global modifiable par le menu de la fenêtre principale, l'onglet Paramètres ou le panneau rapide (bouton « Changer »). |

Pendant la capture d'un nouveau raccourci, Échap annule la modification.

---

## La limite des onglets et l'astuce des deux navigateurs

**Le problème.** Windows voit tous les onglets d'un même navigateur (Chrome,
Edge, Firefox, Brave…) comme **une seule et même application**. Tous les
onglets d'un navigateur utilisent donc la même sortie et le même micro.
AudioSplit ne peut pas changer cette limite de Windows : mettre YouTube sur le
casque et Netflix sur les écouteurs **dans le même navigateur** est impossible
avec le routage système.

### Solution simple : l'astuce des deux navigateurs (recommandée)

Chaque navigateur est une application distincte pour Windows. Utilisez-en
**deux** : chacun reçoit sa propre sortie et son propre micro.

1. Ouvrez deux navigateurs différents : par exemple **Chrome** pour YouTube et
   **Edge** (ou **Firefox**) pour Netflix.
2. Lancez une lecture dans chacun pour qu'ils apparaissent dans le tableau de
   bord (par exemple « Google Chrome » et « Microsoft Edge »).
3. Envoyez Chrome vers vos **écouteurs** et Edge (ou Firefox) vers votre
   **casque**.
4. Enregistrez un profil « Jeu + navigateur » : vous retrouverez ce réglage en
   un clic.

La même astuce fonctionne pour le micro : deux navigateurs peuvent utiliser
deux micros différents (par exemple un micro pour un appel dans Edge et un
autre pour un jeu dans Chrome).

La page **Aide** de l'application rappelle cette méthode.

### Solution avancée : l'extension Chromium (phase 2, optionnelle)

Pour envoyer le son **d'un seul onglet** vers un appareil choisi, sans changer
de navigateur, installez l'extension fournie dans le dossier `extension/`.
Elle capture le son de l'onglet actif et le lit sur la sortie que vous
choisissez. Voir la section suivante.

---

## Extension Chromium (phase 2, optionnelle)

L'extension **AudioSplit — Son de l'onglet** (Manifest V3) se trouve dans le
dossier `extension/` du projet :

| Fichier | Rôle |
| --- | --- |
| `manifest.json` | Déclaration de l'extension (permissions `tabCapture`, `offscreen`, `storage`, `activeTab`). |
| `background.js` | Service worker : récupère le flux de l'onglet et pilote la capture. |
| `offscreen.html` / `offscreen.js` | Document invisible qui lit le son de l'onglet vers l'appareil choisi (`AudioContext.setSinkId`). |
| `popup.html` / `popup.js` / `popup.css` | Fenêtre de l'extension : choix de la sortie, démarrage et arrêt. |
| `icon.png` | Icône de l'extension. |

Prérequis : Chrome, Edge ou Brave récent (**Chromium 116 ou plus**).

### Installation en mode développeur

1. Ouvrez la page des extensions du navigateur :
   - Chrome / Brave : `chrome://extensions`
   - Edge : `edge://extensions`
2. Activez le **Mode développeur** (interrupteur en haut à droite pour Chrome
   et Edge, en bas à gauche pour Brave).
3. Cliquez sur **Charger l'extension non empaquetée** (Chrome, Brave) ou
   **Charger l'extension décompressée** (Edge).
4. Sélectionnez le dossier **`extension`** du projet (celui qui contient
   `manifest.json`).
5. L'extension « AudioSplit — Son de l'onglet » apparaît dans la barre d'outils
   (épinglez-la si besoin).

### Utilisation

1. Ouvrez l'onglet à envoyer (YouTube, Deezer, un lecteur web…) et lancez la
   lecture.
2. Cliquez sur l'icône de l'extension : la fenêtre affiche l'onglet actif et
   la liste des sorties audio.
3. Choisissez la sortie, puis cliquez sur **Envoyer cet onglet vers cette
   sortie**. Le badge « ON » apparaît sur l'icône de l'extension.
4. Le son de cet onglet sort **uniquement** par la sortie choisie. Le reste du
   navigateur (autres onglets, autres applications) reste sur la sortie
   d'AudioSplit.
5. Cliquez sur **Arrêter l'envoi** pour rendre le son de l'onglet à la sortie
   normale. La capture s'arrête aussi si l'onglet est fermé ou si vous
   démarrez la capture d'un autre onglet (« Remplacer la capture »).

Remarques :

- Par défaut, les noms des appareils peuvent être masqués par le navigateur
  (« Sortie audio 1 », « Sortie audio 2 »…). Cliquez sur **Afficher les noms
  des appareils** et acceptez l'autorisation micro : elle sert uniquement à
  lire les noms des sorties.
- Les pages internes du navigateur (`chrome://`, `edge://`, Web Store) ne
  peuvent pas être capturées.
- Une seule capture d'onglet à la fois.
- L'extension est indépendante d'AudioSplit : elle fonctionne même si
  l'application Windows est fermée. Elle ne demande aucun droit administrateur
  et n'envoie aucune donnée sur le réseau.

---

## Où sont enregistrés les réglages

| Réglage | Emplacement |
| --- | --- |
| Routage de chaque application (sortie et micro) et appareils par défaut de Windows | Appliqués via **Windows 11** (même mécanisme que le mélangeur de volume) tant qu'AudioSplit est ouvert. À la fermeture, les routages par application sont effacés et les appareils par défaut changés par AudioSplit sont rétablis. Les profils permettent de les réappliquer au lancement suivant. |
| Volume de chaque sortie (curseur et muet) | Mémorisé par **Windows** (volume général de l'appareil, le même que dans le mélangeur de volume). Il reste actif quand AudioSplit est fermé. |
| Volume de chaque application (curseur et muet) | Réglé sur les sessions de lecture en cours via **Windows** (même réglage que le mélangeur de volume par application). Il n'est pas enregistré dans les profils. |
| Profils, profil actif, raccourci du panneau rapide, thème et option de fermeture | `%APPDATA%\AudioSplit\config.toml` (TOML, UTF-8). |
| Lancement à l'ouverture de Windows | Registre de l'utilisateur courant : `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, valeur `AudioSplit` (créée seulement si l'option est activée dans Paramètres). |

Le fichier de configuration est créé au premier enregistrement d'un profil, d'un
réglage ou d'une option. Exemple :

```toml
version = 1
active_profile = "Jeu + navigateur"
panel_shortcut = "Ctrl+Num9+Num8"
theme = "light"
close_to_tray = true

[[profiles]]
name = "Jeu + navigateur"
default_output = "{0.0.0.00000000}.{bcf792b3-1902-443a-ad5e-34a09c17af1e}"
default_input = "{0.0.1.00000000}.{8ffa9463-54b6-47fb-88b9-40580db1cb94}"

[[profiles.apps]]
exe = "brave.exe"
display_name = "Brave Browser"

[[profiles.apps]]
exe = "powershell.exe"
display_name = "Windows PowerShell"
output = "{0.0.0.00000000}.{46a2f991-d77e-42f3-9fad-7afda620b267}"
```

- `exe` est le nom de l'exécutable en minuscules : c'est la clé de
  l'application.
- `output` et `input` identifient un appareil ; leur absence signifie
  « par défaut Windows ».
- `panel_shortcut` est le raccourci du panneau rapide, au format
  `Modificateurs+Touches` (`Ctrl+Num9+Num8` par défaut). Un texte inconnu ou
  invalide est remplacé par le raccourci par défaut au chargement.
- `theme` vaut `light` (clair, par défaut), `dark` (sombre) ou `system` (suit
  Windows). Une valeur inconnue revient au thème clair sans rendre le fichier
  illisible.
- `close_to_tray` (`true` par défaut) : fermer la fenêtre laisse AudioSplit
  actif dans la zone de notification ; à `false`, fermer la fenêtre quitte
  l'application.
- Si le fichier est illisible ou invalide, AudioSplit le met de côté
  (`config.toml.invalide`) et repart sur des réglages vides avec un message
  d'avertissement. Les valeurs incohérentes (profil actif inexistant, doublons)
  sont corrigées au chargement.

---

## Limites connues

- **Onglets** : Windows ne sépare pas les onglets d'un même navigateur (voir
  l'astuce des deux navigateurs et l'extension Chromium).
- **Applications visibles** : la liste montre les applications qui ont une
  fenêtre principale visible (même sans son en cours) et celles qui ont une
  session audio active. Une application sans fenêtre visible et sans son en
  cours (icône de la zone de notification, service en arrière-plan) n'apparaît
  pas. Les applications du Store hébergées par « Cadre d'application Windows »
  (Calculatrice, Photos…) n'apparaissent que lorsqu'elles jouent ou
  enregistrent du son. Les fenêtres d'outils et les éléments système (bureau,
  barre des tâches, menu Démarrer) ne sont pas listés.
- **Routage d'une application silencieuse** : Windows n'accepte un routage
  par application que lorsque l'application a une session audio. Pour une
  application ouverte mais sans son, AudioSplit retient le choix et l'applique
  dès que le son ou le micro démarre ; ce choix en attente n'est pas conservé
  après la fermeture d'AudioSplit.
- **Basculement immédiat** : la plupart des applications changent de sortie
  tout de suite ; quelques-unes doivent mettre la lecture en pause puis la
  relancer pour recréer leur flux. Un redémarrage complet n'est jamais
  nécessaire.
- **Sons système** : les sons de Windows ne sont pas routés par application
  (ils suivent la sortie par défaut).
- **Volume par application** : le curseur règle le volume de l'application
  dans Windows pour ses lectures en cours (même réglage que le mélangeur de
  volume par application). Une application sans lecture en cours n'a pas de
  curseur ; le volume d'un micro (entrée) n'est pas réglable. Les volumes ne
  sont pas enregistrés dans les profils. Toutes les applications envoyées vers
  la même sortie partagent le volume de cette sortie.
- **Applications protégées** : les applications qui utilisent un flux en mode
  exclusif ou certains sons protégés (DRM) peuvent refuser d'être routés ou de
  changer d'appareil.
- **Appareil débranché** : l'application concernée affiche « Appareil
  introuvable (débranché ?) » (en rouge dans la liste et en orange dans les
  profils) jusqu'à ce que vous choisissiez un autre appareil ou « Par défaut ».
  Un appareil débranché réapparaît automatiquement s'il est rebranché.
- **Profils** : un profil ne contient que les applications présentes au moment
  de l'enregistrement ; les autres applications ne sont pas modifiées. Un
  profil actif n'écrase pas un réglage modifié à la main (il est alors
  désactivé).
- **Windows 10** : le routage par application demande Windows 11. Sur Windows
  10, AudioSplit change seulement les appareils par défaut.
- **Raccourci du panneau rapide** : il n'agit que tant qu'AudioSplit est lancé
  (même masqué dans la zone de notification) ; il doit contenir Ctrl, Alt ou
  la touche Windows, et Échap est réservé pour annuler la capture. Les autres
  applications reçoivent aussi ces touches : le raccourci n'en bloque aucune.
- **Arrêt brutal** : la remise à l'état d'origine se fait à la fermeture normale
  d'AudioSplit (menu « Quitter AudioSplit » ou fermeture de la fenêtre quand
  l'option de la zone de notification est désactivée). Si le processus est tué
  de force (Gestionnaire des tâches, arrêt forcé de Windows), Windows peut
  conserver les routages et les appareils par défaut jusqu'à la prochaine
  fermeture normale.
- **Démarrage automatique** : l'option de l'onglet Paramètres ajoute une entrée
  dans le registre de l'utilisateur courant ; Windows peut la désactiver dans
  le Gestionnaire des tâches. Les thèmes à couleurs libres ne sont pas
  proposés (seulement Clair, Sombre et Système).
- **Mémoire** : la mémoire résidente est libérée après 5 secondes sans
  interaction (environ 1 à 2 Mo affichés par le Gestionnaire des tâches, y
  compris avec le thème Système). La mémoire réservée (commit) reste d'environ
  160 Mo, pour l'essentiel celle du pilote graphique OpenGL chargé par
  `eframe`. La première interaction après une longue inactivité recharge les
  pages libérées, sans perdre l'état ni les réglages.
- **Non inclus** (hors périmètre) : mélangeur avancé (égaliseur, effets,
  mixage), streaming réseau, versions macOS ou Linux.
- **Extension** : nécessite un navigateur Chromium 116 ou plus (Chrome, Edge,
  Brave) ; les pages internes ne sont pas capturables et une seule capture
  d'onglet peut être active à la fois.

---

## Messages d'erreur et dépannage

| Message (interface) | Cause | Solution |
| --- | --- | --- |
| « Application introuvable : elle a peut-être été fermée. La liste va s'actualiser. » | L'application choisie n'a plus de session active. | Relancez la lecture ou l'application, puis actualisez (Ctrl+R). |
| « Appareil introuvable (débranché ?) » (liste rouge / puce orange) | L'appareil mémorisé n'est plus branché ou n'est plus actif. | Rebranchez-le ou choisissez un autre appareil / « Par défaut ». |
| « [Application] : Windows a refusé l'accès à cette application. Elle est peut-être protégée ou lancée par un autre utilisateur. » | Windows a refusé le routage de cette application. | Fermez l'application ou relancez-la sans élévation ; réessayez. |
| « [Application] : Appareil introuvable : l'appareil de sortie a peut-être été fermé ou débranché. Actualisez la liste, puis réessayez. » (ou « le micro ») | L'appareil choisi n'est plus actif. | Rebranchez l'appareil ou choisissez « Par défaut ». |
| « [Application] : Windows n'a pas pu appliquer ce réglage (code 0x…). » | Windows a refusé le routage. | Vérifiez l'appareil, relancez la lecture, réessayez. |
| « Appareil introuvable : il a peut-être été débranché. Actualisez la liste, puis réessayez. » | L'appareil choisi (par défaut ou volume) a disparu. | Rebranchez-le ou actualisez (Ctrl+R). |
| « Ce périphérique de sortie n'offre pas de réglage de volume. » | L'appareil n'expose pas de contrôle de volume. | Utilisez le mélangeur de volume de Windows ou un autre appareil. |
| « [Application] : Cette application n'a pas de lecture en cours à régler. Lancez une lecture, puis réessayez. » | L'application n'a plus de session de lecture active. | Lancez une lecture, puis réessayez. |
| « [Application] : Windows a refusé le réglage du volume de cette application. » / « Windows n'a pas pu régler le volume de cette application (code 0x…). » | Windows a refusé le réglage du volume de l'application. | Relancez la lecture ou l'application, puis réessayez. |
| « Windows a refusé l'accès au réglage de volume de cet appareil. » | Windows a refusé le réglage. | Vérifiez l'appareil, relancez AudioSplit sans élévation, réessayez. |
| « Windows n'a pas pu régler le volume de cet appareil (code 0x…). » | Windows a refusé le réglage. | Vérifiez l'appareil, actualisez (Ctrl+R), réessayez. |
| « Le changement d'appareil par défaut n'est pas disponible sur ce système. » | Interface Windows indisponible. | Mettez Windows à jour. |
| « Le routage par application demande Windows 11. Mettez Windows à jour… » | Windows 10 ou build trop ancien. | Seuls les appareils par défaut sont modifiables. |
| « Le routage par application de Windows 11 n'a pas pu être ouvert (code 0x…). » | Interface de routage indisponible. | Mettez Windows à jour ; redémarrez le service audio Windows. |
| « Impossible de joindre le service audio de Windows (code 0x…). » | Service audio arrêté ou périphériques absents. | Vérifiez que le service « Audio Windows » est démarré et qu'un appareil est branché. |
| « Impossible de lire le fichier de réglages … Les réglages par défaut seront utilisés. » | Fichier `config.toml` illisible. | Le fichier fautif est mis de côté ; recréez vos profils. |
| « Impossible d'activer le lancement avec Windows : … » / « Impossible de désactiver le lancement avec Windows : … » | Le registre de l'utilisateur a refusé l'écriture. | Réessayez ; vérifiez les stratégies de sécurité si le problème persiste. |
| « Impossible d'ouvrir le dossier de réglages : … » | L'Explorateur Windows n'a pas pu être lancé. | Ouvrez le dossier `%APPDATA%\AudioSplit` à la main. |
| « Impossible d'enregistrer les profils dans … » | Droits insuffisants sur `%APPDATA%`. | Vérifiez les droits du dossier `%APPDATA%\AudioSplit`. |
| « Donnez un nom au profil (par exemple « Jeu + navigateur »). » / « Le nom du profil est trop long (48 caractères maximum). » / « Un profil porte déjà le nom « … ». Choisissez un autre nom. » | Nom vide, trop long (48 caractères max) ou déjà utilisé. | Choisissez un autre nom. |
| « Aucune application détectée. Ouvrez vos applications, réglez leur sortie ou leur micro, puis enregistrez le profil. » | Aucune application ouverte ou active au moment de l'enregistrement. | Ouvrez une application puis réessayez. |
| « Windows ne peut pas router cette application tant qu'elle ne joue pas de son. Lancez une lecture, puis réessayez. » (ou « … n'utilise pas le micro. Lancez une capture… ») | L'application n'avait plus de session audio au moment du réglage. | Relancez une lecture (ou la capture du micro), puis réessayez. |
| « Profil « … » appliqué : … » / « Profil « … » — [Application] : … » | Erreur pendant l'application d'un profil (appareil débranché…). | Corrigez l'appareil ; le profil réessaie toutes les 6 secondes. |
| « Windows n'a pas pu changer l'appareil par défaut (code 0x…). » | Refus de Windows. | Vérifiez l'appareil choisi, réessayez. |
| « Impossible de préparer l'icône de la zone de notification : … » / « Impossible d'afficher l'icône dans la zone de notification : … » (suivi de « La fenêtre fonctionne quand même… ») | Icône de notification indisponible. | La fenêtre reste utilisable ; pour tout arrêter, fermez le processus `audiosplit.exe` (gestionnaire de tâches). |
| « Impossible d'installer le raccourci clavier global (code Windows 0x…). Le panneau rapide reste accessible par le bouton « Panneau rapide ». » | Windows a refusé le crochet clavier. | Le panneau reste accessible par le bouton « Panneau rapide » ; redémarrez AudioSplit. |
| « Le raccourci clavier global n'a pas pu démarrer à temps. Redémarrez AudioSplit. » | Le fil du crochet clavier ne répond pas. | Redémarrez AudioSplit. |
| « Le raccourci doit contenir Ctrl, Alt ou la touche Windows, en plus des autres touches. » (ou « Le raccourci contient deux fois la même touche. », « La touche Échap est réservée pour annuler la modification du raccourci. ») | Raccourci composé refusé pendant la capture. | Composez un autre raccourci ; le raccourci précédent reste actif. |

En cas de doute, `audiosplit.exe --diagnostic` affiche l'état audio réel
(appareils, applications, routages) sans rien modifier.

---

## Architecture du projet

```text
.
├── Cargo.toml                 # dépendances, licence et profils de compilation
├── Cargo.lock                 # versions exactes des dépendances
├── build.rs                   # icône, version et ressources Windows
├── LICENSE                    # licence GNU GPL v3 (texte complet)
├── installer/
│   ├── audiosplit.nsi         # script NSIS de l'installateur (choix du dossier)
│   └── build.ps1              # compile la version publiée puis l'installateur
├── dist/
│   └── AudioSplit-2.4.0-setup.exe  # installateur Windows (choix du dossier)
├── assets/
│   ├── icon.ico               # icône de l'exécutable (16 à 256 px, 9 tailles)
│   └── icon.png               # aperçu 256 px
├── examples/
│   └── make_icon.rs           # génère assets/icon.ico et icon.png
├── extension/                 # extension Chromium (phase 2, optionnelle)
│   ├── manifest.json
│   ├── background.js
│   ├── offscreen.html / offscreen.js
│   ├── popup.html / popup.js / popup.css
│   └── icon.png
└── src/
    ├── main.rs                # point d'entrée, options --diagnostic / --version
    ├── config.rs              # configuration TOML, profils, raccourci, validation
    ├── hotkey.rs              # raccourci clavier global (crochet clavier de bas niveau)
    ├── icon.rs                # icône dessinée par code (aucune image requise)
    ├── instance.rs            # instance unique (mutex Windows, réaffichage de la fenêtre)
    ├── system.rs              # démarrage Windows, thème système, mémoire résidente
    ├── tray.rs                # icône et menu de la zone de notification
    ├── audio/
    │   ├── mod.rs             # types partagés (Flow, DeviceInfo, Snapshot, Command…)
    │   ├── engine.rs          # fil de travail : WASAPI, routage, veilleur de profils
    │   ├── policy_config.rs   # interface COM non documentée IAudioPolicyConfigFactory
    │   ├── restore.rs         # remise à l'état d'origine de Windows à la fermeture
    │   └── win.rs             # utilitaires Win32 (processus, icônes, version…)
    └── ui/
        ├── mod.rs             # état de l'interface, barre latérale, barre du haut, toasts
        ├── panel.rs           # panneau rapide (bord droit de l'écran)
        ├── theme.rs           # palettes claire et sombre, styles, icônes vectorielles
        ├── theme_watch.rs     # thème Windows suivi en fil de fond (mode Système)
        ├── dashboard.rs       # page Tableau de bord
        ├── profiles.rs        # page Profils
        ├── settings.rs        # page Paramètres (thème, démarrage, fermeture…)
        └── help.rs            # page Aide
```

Séparation des rôles :

- **Couche audio Windows** (`src/audio/`) : elle possède tous les objets COM et
  tourne dans un **fil de travail** dédié. L'interface ne touche jamais à COM :
  elle envoie des `Command` (changer un appareil par défaut, régler une
  application, activer un profil, actualiser) et reçoit des `Snapshot` (état
  complet) et des `Notice` (messages en français).
  - Énumération : `IMMDeviceEnumerator`, `IAudioSessionManager2`,
    `IAudioSessionEnumerator`, `IAudioSessionControl2` (WASAPI).
  - Routage par application : `IAudioPolicyConfigFactory` (Windows 11),
    méthodes `SetPersistedDefaultAudioEndpoint` /
    `GetPersistedDefaultAudioEndpoint` / `ClearAllPersistedApplicationDefaultEndpoints`,
    appelées par COM direct (vtable) car l'interface n'est pas documentée.
    **Tout ce code est isolé et commenté dans `src/audio/policy_config.rs`.**
    Les trois rôles (`eMultimedia`, `eConsole`, `eCommunications`) sont réglés
    ensemble ; la lecture se fait sur `eMultimedia`.
  - Appareils par défaut : `IPolicyConfig::SetDefaultEndpoint` (rôles console,
    multimédia, communications). L'interface est demandée explicitement par
    `QueryInterface` (IID `f8679f50-850a-41cf-9c72-430f290290c8`) : sur
    Windows 11, le pointeur `IUnknown` de `CPolicyConfigClient` n'a pas la table
    virtuelle d'`IPolicyConfig`.
  - Volume des sorties : `IAudioEndpointVolume` (WASAPI),
    `GetMasterVolumeLevelScalar` / `SetMasterVolumeLevelScalar` et
    `GetMute` / `SetMute`.
  - Volume des applications : `ISimpleAudioVolume` (WASAPI) sur les sessions
    de lecture actives, `GetMasterVolume` / `SetMasterVolume` et
    `GetMute` / `SetMute`.
  - Le veilleur de profil actif réessaie toutes les 6 secondes les
    applications qui ont échoué (appareil débranché) et ne répète pas les
    messages d'erreur identiques.
- **Applications ouvertes** (`src/audio/win.rs` + `src/audio/engine.rs`) :
  `EnumWindows` liste les fenêtres principales visibles et titrées, hors
  fenêtres d'outils, fenêtres « cloaked » (applications du Store en veille,
  autres bureaux virtuels) et classes système (bureau, barre des tâches, menus
  de Windows, cadres des applications du Store) ; le focus n'est pas utilisé.
  Chaque application ouverte est fusionnée avec ses sessions audio actives.
  Windows refusant un routage sans session audio (`E_INVALIDARG`), un choix
  fait sur une application silencieuse est gardé en mémoire (`pending`) et
  appliqué par le fil audio dès qu'une session de lecture ou de micro
  apparaît ; le veilleur de profil fait de même pour un profil actif.
- **Remise à l'état d'origine à la fermeture** (`src/audio/restore.rs`) : le
  fil audio tient un journal des changements de la session (applications
  actuellement routées d'après la dernière photo, appareils par défaut
  d'origine et derniers appareils par défaut choisis par AudioSplit). À la
  fermeture (menu « Quitter » de la zone de notification ou `on_exit`
  d'eframe), un verrou partagé arrête les modifications de routage en cours,
  puis AudioSplit rend leur appareil par défaut aux applications routées,
  efface tous les routages persistants par application
  (`ClearAllPersistedApplicationDefaultEndpoints`) et rétablit chaque appareil
  par défaut changé par AudioSplit si Windows l'utilise encore (un changement
  fait entre-temps par l'utilisateur ou Windows n'est pas écrasé). Au lancement
  suivant, un profil resté actif réapplique ses appareils par défaut et ses
  applications. Les volumes (sorties et applications) ne sont pas modifiés.
- **Logique des profils** (`src/config.rs` + veilleur dans `engine.rs`) :
  lecture/écriture TOML sous `%APPDATA%\AudioSplit`, validation, nettoyage,
  sauvegarde du fichier invalide, application et suivi du profil actif.
- **Interface** (`src/ui/`) : `eframe` / `egui`, thèmes clair et sombre (ou
  thème de Windows), aucune ressource externe. Les icônes d'applications sont
  extraites des exécutables (vrai bitmap du `HICON`, redimensionné proprement) ;
  à défaut, un avatar coloré avec les initiales est dessiné.
- **Paramètres** (`src/config.rs`, `src/system.rs`, `src/ui/settings.rs`) : thème
  enregistré dans `config.toml` (palettes de `theme.rs`), lancement à l'ouverture
  de Windows par la clé `Run` de `HKCU` (`RegCreateKeyExW`, `RegSetValueExW`,
  `RegDeleteValueW`), thème clair/sombre de Windows lu dans
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
  (`AppsUseLightTheme`), option de fermeture vers la zone de notification.
- **Instance unique** (`src/instance.rs`, `src/main.rs`) : mutex Windows
  `Local\AudioSplit.SingleInstance` créé par `CreateMutexW` au lancement
  (`ERROR_ALREADY_EXISTS` ou `ERROR_ACCESS_DENIED` signale une copie déjà
  ouverte) ; la seconde copie retrouve la fenêtre par son titre (`FindWindowW`,
  avec plusieurs essais pendant 1,5 seconde au démarrage) puis la ramène au
  premier plan (`ShowWindow`, `SetForegroundWindow`) avant de s'arrêter.
- **Thème Système en arrière-plan** (`src/ui/theme_watch.rs`) : un fil
  « theme-watch » lit `AppsUseLightTheme` toutes les 1,5 seconde uniquement
  quand le thème « Système » est actif ; il appelle `request_repaint()` vers
  l'interface seulement si le thème a changé. Hors mode Système, le fil dort
  sur son canal sans aucun réveil périodique. L'application du thème se fait
  sur le fil d'interface (`sync_system_theme`).
- **Mémoire résidente** (`src/system.rs`, `src/audio/engine.rs`, `src/ui/mod.rs`) :
  le fil audio compare chaque photo à la précédente (`Snapshot` ignore
  seulement l'horodatage) et n'envoie un message que si un appareil, une
  application, un volume ou un routage a changé ; au repos, la boucle
  d'interface dort. Une actualisation demandée ou un réglage refusé envoie
  quand même une photo horodatée, pour que l'interface lève ses valeurs en
  attente. Une horloge d'activité (`IdleClock`) est mise à jour à chaque
  interaction de l'utilisateur (souris, clavier, fenêtre), pas lors d'un
  simple redessin dû à l'état audio ; le fil « memory-trim » appelle
  `SetProcessWorkingSetSize(-1, -1)` après 5 secondes sans interaction (fenêtre
  masquée ou immobile), puis toutes les 5 secondes tant que l'utilisateur ne
  touche à rien. Les pages libérées restent dans la mémoire virtuelle et
  reviennent à la demande. Les icônes des applications fermées sont retirées
  du cache de textures et les messages éphémères ne réveillent l'interface
  qu'à leur expiration. Le mode Système ne redessine plus toutes les 1,5
  seconde : le fil « theme-watch » absorbe cette lecture et la mémoire reste
  au repos. Le profil de compilation publié utilise `panic = "abort"` pour un
  exécutable plus petit.
- **Raccourci global et panneau rapide** (`src/hotkey.rs`, `src/ui/panel.rs`) :
  crochet `WH_KEYBOARD_LL` dans un fil dédié (« hotkey-hook ») avec sa boucle
  de messages ; il n'intercepte aucune touche. Un raccourci est un ensemble de
  touches maintenues ensemble (modificateurs + 1 à 4 touches), comparé à chaque
  appui et déclenché une seule fois par appui. La capture d'un nouveau
  raccourci passe par le même crochet. L'entrée brute clavier de winit est
  retirée au démarrage (`RegisterRawInputDevices` / `RIDEV_REMOVE`) pour que
  le crochet reste actif quand une fenêtre d'AudioSplit a le focus ; un fil
  « hotkey-wake » réveille l'interface sans retarder le crochet. Le panneau est
  une vue immédiate egui (`show_viewport_immediate`) dans une fenêtre sans
  bordure, toujours au premier plan, positionnée sur la zone de travail de
  l'écran principal (`GetMonitorInfoW`, `GetDpiForMonitor`).

---

## Tests et diagnostic

```powershell
cargo test
```

Tests unitaires inclus :

- `config.rs` : création, chargement, sauvegarde, validité du TOML, doublons,
  fichier invalide mis de côté, profil actif incohérent.
- `audio::policy_config` : format de l'identifiant d'appareil (sortie et
  entrée) et aller-retour.
- `audio::restore` : journal des modifications de la session (appareils par
  défaut d'origine mémorisés une fois, plan extrait une seule fois) et choix
  des appareils par défaut à rétablir (seulement si AudioSplit les a changés et
  que Windows utilise toujours son choix).
- `audio::engine` : textes d'erreur et de confirmation en français (routage
  et volumes, sortie et micro), choix des processus ciblés (sessions audio,
  autre flux, processus de fenêtre d'une application silencieuse), priorité du
  choix en attente dans les menus, réglages en attente (choix manuel conservé,
  attentes de profil effacées au changement de profil), mise en forme des noms,
  conversion du volume en pourcentage.
- `audio::win` : les classes de fenêtres système (bureau, barre des tâches,
  menus de Windows, cadres des applications du Store) sont ignorées par la
  détection des applications ouvertes.
- `config.rs` : le raccourci `panel_shortcut` est enregistré et un texte
  invalide revient au raccourci par défaut ; le thème (`theme`) est lu, une
  valeur inconnue revient au thème clair, et l'option `close_to_tray` est
  enregistrée (vraie par défaut).
- `instance.rs` : mutex d'instance unique (exclusif tant que le garde est
  vivant) et boucle de recherche de fenêtre qui abandonne sans bloquer.
- `system.rs` : ligne de commande du lancement avec Windows (chemin entre
  guillemets), textes d'erreur en français et horloge d'inactivité.
- `ui::theme_watch` : la surveillance du thème ne réveille l'interface que si
  le thème de Windows diffère de celui affiché, et reste silencieuse quand le
  mode Système est désactivé ; un test à dépendances injectées le vérifie.
- `audio` (`mod.rs`) : égalité de deux photos audio (l'horodatage est ignoré,
  un changement de volume ou de routage est détecté).
- `ui::theme` : bascule clair/sombre de la palette et contraste des icônes
  selon la couleur de fond.
- `hotkey.rs` : validation, formatage, analyse et libellés des raccourcis ;
  déclenchement (une seule fois par appui), normalisation du pavé numérique
  (Verr. num. éteint), capture d'un raccourci, refus et annulation.

Diagnostic sans fenêtre ni modification :

```powershell
.\target\release\audiosplit.exe --diagnostic
```

Exemple de sortie :

```text
AudioSplit 2.4.0 — diagnostic
Build Windows : 26200
Fichier de réglages : C:\Users\<vous>\AppData\Roaming\AudioSplit\config.toml
Raccourci du panneau rapide : Ctrl + Num 9 + Num 8
Thème : Clair
Lancement avec Windows : désactivé
Routage par application : disponible

Sorties (3) :
  - Haut-parleurs (Realtek(R) Audio) · volume 80 %  {0.0.0.00000000}.{…}
  - casque Realtek HD Audio 2nd output (Realtek(R) Audio) [par défaut] · volume 60 %  {0.0.0.00000000}.{…}
  …

Applications détectées (2) :
  - Brave Browser (brave.exe) [son] — sortie : par défaut · micro : par défaut · volume 100 % · pids sortie [14456] / entrée [] / processus [14456]
  - Bloc-notes (notepad.exe) [] — sortie : par défaut · micro : par défaut · volume non réglable · pids sortie [] / entrée [] / processus [17112]
```

---

## Licence

AudioSplit est un logiciel libre, publié sous la **licence GNU General Public
License, version 3** (ou toute version ultérieure ; identifiant SPDX :
`GPL-3.0-or-later`). Le texte complet est dans le fichier [LICENSE](LICENSE).

Copyright (C) 2026 Warfare01.

Ce programme est distribué dans l'espoir qu'il sera utile, mais SANS AUCUNE
GARANTIE, sans même la garantie implicite de COMMERCIALISATION ou D'ADAPTATION
À UN USAGE PARTICULIER. Consultez la licence pour plus de détails.

Vous pouvez redistribuer et modifier AudioSplit selon les termes de la licence
GPL v3 ; toute version modifiée distribuée doit rester sous cette même licence
et fournir son code source. Les dépendances (eframe, egui, tray-icon, windows,
serde, toml, winresource, image) gardent leurs propres licences, compatibles
avec la GPL v3.
