# CAMU Cartes

Gestion de la production des cartes CAMU : lots reçus des entreprises, production, rejets, doublons, livraisons et stock. Une seule app pour Windows, Android et Linux, faite avec Rust, Tauri 2 et Svelte.

## Installer

Téléchargez le fichier de votre appareil dans la [dernière version](https://github.com/like2300/camu-cartes/releases/latest) :

| Appareil | Fichier |
| --- | --- |
| Windows 10 ou 11 (64 bits) | `CAMU-Cartes_…_windows.exe` |
| Android 8 ou plus | `CAMU-Cartes_…_android.apk` |
| Ubuntu, Debian | `CAMU-Cartes_…_linux.deb` |

Windows affiche « Windows a protégé votre ordinateur », car l'installateur n'a pas de certificat Microsoft payant. Vérifiez que le fichier vient de cette page, puis cliquez sur « Informations complémentaires » et « Exécuter quand même ». Android demande d'autoriser l'installation depuis votre navigateur.

L'app cherche ensuite ses mises à jour ici toute seule. Chaque fichier est signé, et la signature est vérifiée avant l'installation.

## Connecter un téléphone

1. Sur l'ordinateur : Réglages, « Partager entre appareils », puis « Connecter un appareil ».
2. Sur le téléphone : « Rejoindre un espace », puis scannez le QR code ou tapez le code. Il marche une fois, pendant 10 minutes.

## Données et sécurité

- Les données restent sur l'appareil. La synchronisation est facultative.
- Avec la synchronisation, tout est chiffré sur l'appareil avant l'envoi (XChaCha20-Poly1305). Le serveur Supabase ne peut pas lire les dossiers. La clé passe seulement par le code de connexion.
- La base locale n'est pas chiffrée : le code PIN protège l'app, pas le disque. Protégez aussi la session Windows et l'écran du téléphone.
- Gardez une sauvegarde (Réglages, Données). Si tous les appareils sont perdus, les données en ligne sont illisibles.
- Aucun dossier réel ne doit entrer dans ce dépôt.

## Développer

Il faut [Rust](https://rustup.rs), [Bun](https://bun.sh) et les [outils de Tauri](https://v2.tauri.app/start/prerequisites/).

```bash
bun install
bun run tauri dev
```

Vérifications :

```bash
cargo test -p camu-core
bun run check
```

- `crates/core` : toute la logique (données, imports, rapports, comptes, synchronisation), sans interface.
- `src` : l'interface Svelte.
- `src-tauri` : fenêtre, fichiers et mises à jour. Le projet Android est dans `src-tauri/gen/android`.
- `supabase` : les tables et fonctions du serveur.

## Publier une version

Changez `version` dans `package.json`, puis poussez sur `main`. GitHub Actions compile le .exe, l'APK et le .deb, et essaie l'app sur Windows et Linux. Ensuite, sur l'ordinateur qui a les clés :

```bash
bun scripts/release.ts fetch
```

```bash
bun scripts/release.ts publish "Ce qui change"
```

Pour tout compiler en local à la place : `bun scripts/release.ts build`.

Les clés de signature sont dans `.secrets/`, hors du dépôt. **Gardez-en une copie en lieu sûr** : sans elles, les apps installées refusent toute mise à jour.
