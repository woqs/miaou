# Miaou

Miaou est un prototype de navigateur construit directement sur l’API publique de **Servo**, avec une interface native **egui / winit**. La navigation est libre : Miaou n’ajoute pas de politique de blocage des ressources locales ou distantes. La validation fonctionnelle actuelle porte sur **macOS** ; le suivi Linux est déclaré dans l’issue #2.

Ce n’est pas encore un navigateur complet ni un environnement sécurisé pour ouvrir des documents non fiables.

## Prérequis

- macOS pour la validation actuelle ; Linux reste à valider dans #2.
- Rust **1.95 ou une version ultérieure** pour egui 0.38.1. La toolchain utilisée pour les vérifications est **1.99.1**.
- Les outils de développement Apple requis par les dépendances natives. Les vérifications locales ont été effectuées avec les Command Line Tools, sans installer Xcode complet.

Si nécessaire, rendre les outils Rust accessibles dans le shell :

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## Ouvrir un document

Depuis la racine du dépôt :

```sh
cargo run -- fixtures/hello.html
```

Le CLI attend exactement **un chemin de fichier HTML local initial**. Il canonise ce chemin, le convertit en URL `file://`, puis laisse Servo charger et rendre le document. Un chemin absolu est également accepté. Si le fichier est absent ou illisible, la commande retourne un code d’échec avec le chemin et la cause système, sans ouvrir de fenêtre.

Pour les fixtures de navigation :

```sh
cargo run -- fixtures/navigation-a.html
```

## Barre de navigation

La barre au-dessus du document contient :

- un champ affichant l’URL courante, modifiable avec la touche **Entrée** pour lancer la navigation ;
- les boutons **Précédent** et **Suivant**, basés sur l’historique public de Servo et activés selon `can_go_back` / `can_go_forward`.

Le champ accepte les URL absolues valides, notamment `file://`, HTTP et HTTPS, sans liste de schémas restreinte par Miaou. Servo reste responsable des schémas qu’il sait charger. Après un chargement, une redirection ou un déplacement dans l’historique, le délégué Servo synchronise le champ avec l’URL réellement courante.

Une URL invalide affiche **« URL invalide »** : aucune navigation n’est démarrée et le document courant reste ouvert. Les ressources référencées par une page suivent le comportement normal de Servo, sans restriction Miaou ajoutée.

Exemple avec les fixtures A/B : depuis le document A, remplacer dans le champ `navigation-a.html` par `navigation-b.html` dans l’URL `file://` affichée, puis appuyer sur Entrée. Les boutons permettent ensuite de revenir à A et de retourner à B.

## Interactions dans les pages

La fixture `fixtures/input.html` permet de vérifier les interactions avec le contenu Servo :

```sh
cargo run -- fixtures/input.html
```

Les déplacements et clics du bouton principal de la souris sont transmis avec `WebView::notify_input_event`. Les caractères, Backspace et les touches communes du mapping sont également transmis. Les coordonnées physiques de la fenêtre sont converties en coordonnées locales du WebView en soustrayant la barre ; les points situés dans la barre ou hors du contenu sont ignorés.

Le routage utilise `EventResponse::consumed` d’egui et le focus du WebView : les clics et frappes destinés à la barre ne sont pas envoyés au document. Un clic dans le contenu redonne le focus à Servo.

## Architecture

- `src/domain.rs` : `LocalDocument` et la valeur `NavigationUrl`, avec validation et erreur d’URL, sans dépendance à Servo ou egui.
- `src/application.rs` : `DocumentLoader`, `NavigationState`, le port `NavigationPort` et les cas d’utilisation de soumission d’URL et d’historique.
- `src/composition.rs` : l’enchaînement chargement initial/rendu avec un renderer injecté.
- `src/infrastructure.rs` : l’adaptateur de lecture du système de fichiers.
- `src/input_adapter.rs` : la conversion des coordonnées et des événements `winit` vers les types publics d’entrée Servo, avec routage des événements consommés par egui et replis `Unidentified` pour les touches non mappées.
- `src/servo_adapter.rs` : l’adaptateur Servo/`winit`/egui. `ServoNavigator` implémente `NavigationPort` avec `WebView::load`, `go_back`, `go_forward`, `can_go_back` et `can_go_forward`. Les délégués `notify_url_changed` et `notify_history_changed` synchronisent l’état applicatif et le champ. Les entrées du contenu utilisent `notify_input_event` et `set_focused`.
- `src/main.rs` : le point d’entrée du CLI et l’assemblage des adaptateurs réels.

### Choix de l’adaptateur UI

**egui 0.38.1 / egui_glow** fournit les widgets portables ; ce n’est pas un moteur web de remplacement. Sa version partage `glow 0.17` et `winit 0.30.13` avec Servo.

Le contenu Servo utilise l’API publique `WindowRenderingContext::offscreen_context`. À chaque frame, Miaou peint le WebView hors écran, copie le résultat dans la zone située sous la barre, peint egui dans la fenêtre, puis appelle une seule fois `present()`. Cette séparation évite que la barre masque le document et garde les widgets hors du domaine applicatif.

## Vérifications locales

Installer les composants de contrôle dans la toolchain utilisateur si nécessaire :

```sh
rustup component add rustfmt clippy
```

Puis exécuter :

```sh
cargo fmt -- --check
cargo clippy --all-targets --no-deps -- -D warnings
cargo check --all-targets
cargo test --no-fail-fast
```

La suite contient **32 tests** : six pour les arguments et le chargeur local, deux pour les erreurs du CLI, trois pour la composition, un pour la conversion en URL `file://`, trois pour le layout de la barre, sept pour la validation d’URL et l’historique avec un port factice, et dix pour la conversion et le routage des événements d’entrée. Les tests de permissions restaurent les modes et suppriment leurs fichiers temporaires.

### Preuves manuelles macOS de #7 et #9

Le parcours suivant a été observé manuellement sur macOS :

- affichage initial de A, de son URL `file://` et de sa ressource CSS locale en vert/gras ;
- erreur explicite pour une URL invalide, sans remplacer le document ;
- saisie de l’URL `file://` de B, puis **Précédent** et **Suivant**, avec URLs et états des boutons synchronisés ;
- saisie d’une URL HTTP servie uniquement sur `127.0.0.1` avec un port éphémère, puis historique entre les documents `file://` et HTTP.

Le serveur HTTP temporaire a été arrêté après le test. Les requêtes du document et de sa CSS ont reçu des réponses 200. Les requêtes `/favicon.ico` ont reçu des 404, car les fixtures ne fournissent pas d’icône. Les validations visuelles sont manuelles ; les tests automatiques ne prétendent pas les remplacer.

#### Parcours des interactions #9

Avec `fixtures/input.html`, le parcours manuel a confirmé :

- la saisie de `Miaoux` puis Backspace dans **Empty input**, qui affiche `Miaou` ;
- la conservation de `page` dans **Page input** lorsque `x` est saisi dans la barre d’URL sans Entrée ;
- le clic sur **Open document B**, l’affichage de B et de son URL, puis le retour à la fixture avec **Précédent**.

## Limites de cette tranche

- Le mapping clavier couvre les caractères et les touches communes nécessaires à cette story. Les touches non mappées utilisent un repli `Unidentified` et peuvent ne pas produire l’action attendue. Les touches mortes et l’IME ne sont pas prises en charge.
- La molette, le tactile, le glisser-déposer, les boutons secondaires/menus contextuels et les raccourcis avancés ou le presse-papiers ne sont pas inclus. Tab est consommé par egui pour son propre focus : la navigation par Tab dans la page n’est pas encore garantie.
- Le CLI initial reste limité à un fichier local ; pas d’onglets, de favoris, de téléchargements ou d’historique avancé.
- L’E2E automatisé complet, les mesures de performance et le packaging `.app` ne sont pas inclus.
- Linux reste à valider dans #2.

Les avertissements de link `__eh_frame` et OpenGL `GLD_TEXTURE_INDEX_2D` déjà observés restent visibles dans les journaux ; ils ne sont pas masqués et le rendu a été validé manuellement malgré leur présence.
