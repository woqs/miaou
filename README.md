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

Avec la feature `egui_glow/clipboard`, **Cmd+V** insère le texte du presse-papiers système à la position du curseur et remplace la sélection éventuelle. Le collage ne lance pas de navigation avant **Entrée**. Un presse-papiers non textuel laisse le champ inchangé, sans crash.

Le champ accepte les URL absolues valides, notamment `file://`, HTTP et HTTPS, sans liste de schémas restreinte par Miaou. Servo reste responsable des schémas qu’il sait charger. Après un chargement, une redirection ou un déplacement dans l’historique, le délégué Servo synchronise le champ avec l’URL réellement courante.

Une URL invalide affiche **« URL invalide »** : aucune navigation n’est démarrée et le document courant reste ouvert. Les ressources référencées par une page suivent le comportement normal de Servo, sans restriction Miaou ajoutée.

Exemple avec les fixtures A/B : depuis le document A, remplacer dans le champ `navigation-a.html` par `navigation-b.html` dans l’URL `file://` affichée, puis appuyer sur Entrée. Les boutons permettent ensuite de revenir à A et de retourner à B.

## Onglets

La barre d’onglets au-dessus de la barre de navigation permet de :

- cliquer sur un onglet pour l’activer, avec son titre ou son URL comme libellé de repli ;
- cliquer sur **+** ou utiliser **Cmd+T** pour ouvrir un nouvel onglet `about:blank` ;
- cliquer sur **×** pour fermer l’onglet correspondant, ou utiliser **Cmd+W** pour fermer l’onglet actif ;
- fermer la fenêtre lors de la fermeture du dernier onglet, par **×** ou **Cmd+W**.

Chaque onglet conserve son propre document, son URL, son champ de saisie, son historique et l’état de ses champs HTML. Seul le WebView actif est visible et interactif.

Les onglets ont une largeur de **240 points maximum** et **80 points minimum**. Leur largeur diminue, espaces compris, pour faire tenir davantage d’onglets avant tout débordement. Les titres sont alors tronqués et leur texte complet reste disponible au survol. Lorsque tous les onglets ont atteint le minimum et débordent encore, la molette au-dessus de la barre les fait défiler horizontalement. L’onglet actif est automatiquement ramené dans la zone visible lors d’un changement, et le bouton **+** reste fixe hors de cette zone.

## Interactions dans les pages

La fixture `fixtures/input.html` permet de vérifier les interactions avec le contenu Servo :

```sh
cargo run -- fixtures/input.html
```

Les déplacements et clics du bouton principal de la souris sont transmis avec `WebView::notify_input_event`. Les caractères, Backspace et les touches communes du mapping sont également transmis. Les coordonnées physiques de la fenêtre sont converties en coordonnées locales du WebView en soustrayant les deux barres ; les points situés dans les barres ou hors du contenu sont ignorés.

Le routage utilise `EventResponse::consumed` d’egui et le focus du WebView : les clics et frappes destinés à la barre ne sont pas envoyés au document. Un clic dans le contenu redonne le focus à Servo.

## Défilement

La fixture locale haute et large permet de vérifier les directions et les butées sans réseau :

```sh
cargo run -- fixtures/scroll.html
```

Les deltas `LineDelta` et `PixelDelta` de winit sont convertis en `InputEvent::Wheel` avec les modes Servo `DeltaLine` et `DeltaPixel`, sans multiplicateur arbitraire. Seule la position de l’onglet actif change, sans modifier le focus clavier. Les événements consommés par egui, les deltas nuls ou non finis et les positions hors du document sont ignorés.

La molette sur la barre d’onglets continue à faire défiler les onglets horizontalement sans déplacer le document. Chaque onglet conserve sa propre position de défilement lors des changements d’onglet. Miaou n’ajoute pas d’animation, de rebond ou de physique de défilement personnalisée.

## IntersectionObserver

La fixture locale permet de vérifier le callback sans réseau :

```sh
cargo run -- fixtures/intersection-observer.html
```

Au chargement, le marqueur fixe affiche **waiting** et la cible est hors du viewport. Lorsque au moins la moitié de la cible devient visible après défilement, le callback IntersectionObserver fait passer le marqueur fixe et celui de la cible à **intersecting**. Si l’API est absente, le marqueur affiche **unsupported**.

Miaou part de `Preferences::default()` et ne surcharge que `dom_intersection_observer_enabled = true`. Ces préférences sont transmises avec `ServoBuilder::preferences` à l’instance Servo partagée par tous les onglets, sans patch moteur. Cette activation améliore la compatibilité API et console ; elle ne corrige ni les masks SVG, ni le débordement Wikipedia, ni le responsive Pokémon.

## Architecture

- `src/domain.rs` : `LocalDocument` et la valeur `NavigationUrl`, avec validation et erreur d’URL, sans dépendance à Servo ou egui.
- `src/application.rs` : `DocumentLoader`, `NavigationState`, le port `NavigationPort`, les cas d’utilisation de soumission d’URL et d’historique, ainsi que `TabCollection` pour l’activation et la fermeture des onglets sans dépendance à Servo ou egui.
- `src/composition.rs` : l’enchaînement chargement initial/rendu avec un renderer injecté.
- `src/infrastructure.rs` : l’adaptateur de lecture du système de fichiers.
- `src/input_adapter.rs` : la conversion des coordonnées et des événements `winit` vers les types publics d’entrée Servo, y compris `MouseScrollDelta` vers `InputEvent::Wheel`, avec routage des événements consommés par egui, replis `Unidentified` pour les touches non mappées et commandes globales **Cmd+T** / **Cmd+W**.
- `src/servo_adapter.rs` : l’adaptateur Servo/`winit`/egui. `ServoNavigator` implémente `NavigationPort` avec `WebView::load`, `go_back`, `go_forward`, `can_go_back` et `can_go_forward`. Chaque onglet possède son WebView, son délégué et son état de navigation ; les délégués `notify_url_changed`, `notify_history_changed` et `notify_page_title_changed` synchronisent l’état applicatif, le champ et le titre. Les entrées du contenu utilisent `notify_input_event` et `set_focused`.
- `src/main.rs` : le point d’entrée du CLI et l’assemblage des adaptateurs réels.

### Choix de l’adaptateur UI

**egui 0.38.1 / egui_glow** fournit les widgets portables ; ce n’est pas un moteur web de remplacement. Sa version partage `glow 0.17` et `winit 0.30.13` avec Servo. La feature `egui_glow/clipboard` est activée pour le collage : elle utilise le chemin officiel `egui-winit` / `arboard 3.7.0`, sans adaptateur maison. `egui-winit` impose la feature `arboard/image-data`, dont les dépendances ont été relues dans `Cargo.lock`.

Le contenu Servo utilise l’API publique `WindowRenderingContext::offscreen_context`. Tous les onglets partagent le même contexte de rendu hors écran, tandis que `hide` / `show` et `set_focused` ne laissent visible et interactif que le WebView actif. À chaque frame, Miaou peint ce WebView hors écran, copie le résultat dans la zone située sous les deux barres, peint egui dans la fenêtre, puis appelle une seule fois `present()`. Cette séparation évite que les barres masquent le document et garde les widgets hors du domaine applicatif.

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

La suite contient **52 tests** : six pour les arguments et le chargeur local, deux pour les erreurs du CLI, trois pour la composition, un pour la conversion en URL `file://`, huit pour le layout des deux barres, le repli du titre sur l’URL, les largeurs dynamiques des onglets et la configuration des préférences Servo, sept pour la validation d’URL et l’historique avec un port factice, quinze pour la conversion et le routage des événements d’entrée dont cinq pour la molette et le trackpad, et dix pour la collection d’onglets et les raccourcis globaux. Les tests de permissions restaurent les modes et suppriment leurs fichiers temporaires. L’activation de `egui_glow/clipboard` ne change pas ce nombre : aucun routage personnalisé n’a été nécessaire et le comportement du presse-papiers système est couvert par les preuves manuelles de #15.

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

### Preuves manuelles macOS de #11

Le parcours des onglets a été observé manuellement sur macOS :

- ouverture avec **+** et **Cmd+T** d’un onglet `about:blank`, puis fermeture avec **×** et **Cmd+W** ;
- conservation indépendante des documents, URLs, historiques et saisies HTML lors des changements d’onglet ;
- activation d’un onglet voisin après fermeture de l’onglet actif et fermeture de la fenêtre avec le dernier onglet ;
- absence de frappes parasites dans le document lors des raccourcis globaux ;
- fond uniforme des onglets, survol visible de la croix, défilement horizontal à la molette, retour de l’onglet actif dans la zone visible et bouton **+** fixe ;
- réduction dynamique des onglets de **240 à 80 points** avant le défilement, titres tronqués avec texte complet au survol, et rendu conservé après redimensionnement et changement d’onglet.

### Preuves manuelles macOS de #14

Le défilement a été observé manuellement sur macOS :

- directions et butées validées sur `fixtures/scroll.html`, avec les marqueurs haut, milieu, bas et droite ;
- conservation indépendante de `SCROLL_TOP` dans le premier onglet et de `SCROLL_MIDDLE` dans le second lors des changements d’onglet ;
- défilement horizontal de la barre d’onglets sans mouvement du document actif ;
- défilement vertical de `https://fr.wikipedia.org/` dans le sens attendu.

Un diagnostic temporaire utilisant l’API publique `evaluate_javascript` a produit 608 échantillons sur Wikipedia FR : `innerWidth = 1512`, `scrollWidth = 3460`, `innerHeight = 743`, `scrollHeight = 3941` et `dpr = 2`. Les positions sont restées dans les limites du document : `scrollX` de 0 à 875 pour un maximum de 1948, et `scrollY` de 0 à 2067 pour un maximum de 3198. Le débordement horizontal de la page est donc réel ; les zones vides et défauts de rendu ne sont pas attribués à un dépassement du routeur. Toute l’instrumentation temporaire a été retirée avant les tests finaux.

### Preuves manuelles macOS de #15

Le collage a été validé manuellement sur macOS avec la seule activation de `egui_glow/clipboard` :

- collage de `https://example.com/` sans navigation avant **Entrée**, puis chargement d’Example Domain après **Entrée** ;
- remplacement exact d’une sélection par `https://www.iana.org/domains/example`, sans concaténation, puis chargement d’IANA ;
- conservation du message **URL invalide** et du document courant avec `not a valid URL` ;
- conservation de `A` dans **Empty input** lors d’un collage dans la barre, puis champ inchangé après le collage d’une image non sensible, sans crash ;
- absence de régression de **Cmd+T**, **Cmd+W** et du défilement haut/bas sur `fixtures/scroll.html`.

Les 51 tests existants et les contrôles statiques passent. Aucun routage personnalisé n’a été ajouté et aucun test unitaire supplémentaire n’a été nécessaire pour cette activation de feature. Le cas d’un presse-papiers **réellement vide** n’a pas été testé séparément, avec l’accord de l’utilisateur ; seul le cas image/non textuel a été validé.

### Preuves manuelles macOS de #18

Le parcours IntersectionObserver a été observé manuellement sur macOS :

- affichage initial de **waiting** sur `fixtures/intersection-observer.html`, avec la cible hors du viewport ;
- passage du marqueur fixe et de celui de la cible à **intersecting** après défilement d’au moins la moitié de la cible dans le viewport ;
- absence d’erreur `Intersection Observers not supported` dans le terminal ;
- ouverture de `https://tcg.pokemon.com/fr-fr/tcgl/` avec **Tout rejeter**, sans erreur IntersectionObserver non supportée dans le terminal.

Le journal contient uniquement l’avertissement OpenGL `GLD_TEXTURE_INDEX_2D` déjà connu. Ces preuves valident la compatibilité API et console, pas un correctif des masks, du layout ou du responsive.

## Limites de cette tranche

- Le mapping clavier couvre les caractères et les touches communes nécessaires à cette story. Les touches non mappées utilisent un repli `Unidentified` et peuvent ne pas produire l’action attendue. Les touches mortes et l’IME ne sont pas prises en charge.
- Le tactile, le zoom par pincement, le glisser-déposer, les boutons secondaires/menus contextuels et les raccourcis avancés ne sont pas inclus. Le défilement molette/trackpad ne comprend pas d’animation ou de rebond personnalisé. Tab est consommé par egui pour son propre focus : la navigation par Tab dans la page n’est pas encore garantie.
- Seul le collage de texte dans la barre d’URL est validé. Les opérations copier/couper et le collage dans les champs HTML ne sont pas couverts, pas plus que les autres usages du presse-papiers ; le cas réellement vide n’a pas été testé séparément. Le focus automatique de l’URL sur nouvel onglet et l’affichage de la destination des liens au survol ne sont pas encore inclus. Les carrés noirs et le débordement de mise en page observé sur Wikipedia ont été diagnostiqués dans #17 ; leurs correctifs moteur restent à arbitrer dans des stories séparées.
- Le CLI initial reste limité à un fichier local. La réorganisation, l’épinglage et la restauration des onglets ne sont pas encore inclus, pas plus que les favoris, téléchargements ou l’historique avancé.
- L’E2E automatisé complet, les mesures de performance et le packaging `.app` ne sont pas inclus.
- Linux reste à valider dans #2.

Les avertissements de link `__eh_frame` et OpenGL `GLD_TEXTURE_INDEX_2D` déjà observés restent visibles dans les journaux ; ils ne sont pas masqués et le rendu a été validé manuellement malgré leur présence.
