# Miaou

Miaou est un prototype de navigateur local construit directement sur l’API publique de **Servo**, avec une petite coquille native `winit`. La première tranche ouvre un fichier HTML explicitement fourni et affiche son rendu dans une fenêtre macOS.

Ce n’est pas encore un navigateur complet ni un environnement sécurisé pour ouvrir des documents non fiables.

## Prérequis

- macOS pour la première validation ; le suivi Linux est déclaré dans l’issue #2.
- Rust via `rustup`. La toolchain utilisée pour cette tranche est **1.99.1**.
- Les outils de développement Apple requis par les dépendances natives. Les vérifications locales ont été effectuées avec les Command Line Tools, sans installer Xcode complet.

Si nécessaire, rendre les outils Rust accessibles dans le shell :

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## Ouvrir la fixture

Depuis la racine du dépôt :

```sh
cargo run -- fixtures/hello.html
```

Un chemin absolu est également accepté. Le programme attend exactement un argument. Il canonise ce chemin, le convertit en URL `file://`, puis laisse Servo charger et rendre le document. Fermer la fenêtre termine l’application.

La fixture attendue contient le texte :

```text
Hello from Miaou
```

## Architecture

- `src/domain.rs` : le document local, sans dépendance à Servo.
- `src/application.rs` : le cas d’utilisation et le port `DocumentLoader`.
- `src/infrastructure.rs` : l’adaptateur de lecture du système de fichiers.
- `src/servo_adapter.rs` : l’adaptateur natif Servo/`winit`, isolé du domaine.
- `src/main.rs` : la racine de composition du CLI.

Le chargeur valide la lecture du fichier avant que Servo ne charge sa propre URL. Cette première tranche privilégie un chemin court et explicite plutôt qu’une abstraction supplémentaire.

## Vérifications locales

Installer les composants de contrôle dans la toolchain utilisateur si nécessaire :

```sh
rustup component add rustfmt clippy
```

Puis exécuter :

```sh
cargo fmt -- --check
cargo clippy --all-targets --no-deps -- -D warnings
cargo test
```

La suite actuelle contient cinq tests : quatre pour le CLI et le chargement local, et un pour la conversion du chemin en URL `file://`.

## Limites de cette tranche

- Une seule fixture locale explicite ; pas d’onglets, d’historique ou de favoris.
- Le blocage du réseau et des autres fichiers locaux n’est pas encore implémenté.
- Les erreurs de navigation, l’E2E automatisé complet, les mesures et le packaging ne sont pas inclus.
- Linux reste à valider dans #2.

La revue locale de #3 a confirmé manuellement le texte `Hello from Miaou` dans la fenêtre native macOS. Les tests automatisés ne remplacent pas cette validation visuelle ; aucune capture d’écran automatisée n’est conservée.
