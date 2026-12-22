# Scène de référence et protocole de comparaison des stacks (M0, S1-b)

Une seule scène, implémentée à l'identique en **Rust natif** (DirectComposition + Direct2D + DirectWrite),
**Rust + Slint** et **C++ + Qt Quick**. Elle reprend les écrans validés de la préproduction (Launcher 01 à 04) et le
DS-01. Ce document est la source : un écart d'une implémentation est un défaut de cette implémentation, ou une limite
de sa stack à documenter.

## 1. La scène

- **Cadre** fin par écran (6 DIP, rayon intérieur 16, `surface.obsidian`), tous les écrans, DPI de chacun.
- **Launcher** en bas de l'écran principal, centré, 560 DIP de large, qui **émerge du cadre** par des congés concaves
  de 12 DIP (un seul tracé avec le cadre). Hauteur : en-tête « Favoris » ou « Résultats » + 5 entrées visibles +
  séparateur + champ de recherche.
- **Champ de recherche** éditable : loupe intégrée, 16 DIP entre loupe et texte, curseur, sélection, Ctrl+A, retour
  arrière, `> Commandes` à droite à vide seulement. Saisie au clavier réel (IME non exigé, mais à noter).
- **Liste** : catalogue fixe de 240 entrées (fichier `catalog.json` partagé : nom, description, icône parmi 24),
  filtrée à chaque frappe (préfixe puis sous-chaîne, insensible à la casse et aux accents), défilement si plus de
  5 résultats. Entrée de 52 DIP, icône 32 DIP, 12 DIP d'écart, deux lignes 14/12 DIP, trois points à droite.
- **Typographie** : Inter (titre d'entrée 14 medium, description 12 regular, en-tête 11), chiffres tabulaires, ellipse
  sur nom long. Police embarquée identique pour les trois (fichier `.ttf` partagé, OFL).
- **États** : repos sans fond, survol (fond `state.hover`, 90 ms), sélection clavier (`state.selected` + repère
  visible hors survol), focus du champ (`state.focus`), pressé.
- **Satellite** : clic sur les trois points ou touche Menu/Maj+F10 → les points se déplacent vers l'extérieur du
  launcher et **s'étendent** en un panneau indépendant (220 DIP, rayon 12) avec en-tête icône + nom et 4 actions.
  Wallpaper visible entre les deux surfaces. Échap ou clic extérieur le referme ; le slot d'origine reste surligné.
- **Animations interruptibles** : ouverture et fermeture du launcher (ressort, ~250 ms), du satellite (~200 ms),
  hover. Une inversion en cours repart de l'état courant, sans saut ni file d'attente.
- **Matière** : variante opaque (M01) et variante translucide (M02/M03, flou de l'arrière-plan si la stack le permet,
  sinon le repli est documenté).
- **Hit-testing** : hors du cadre, du launcher et du satellite, les clics passent aux fenêtres du dessous.
- **Accessibilité** : champ, liste, entrées et actions exposés à UI Automation (nom, rôle, état sélectionné) ;
  vérifié avec Accessibility Insights ou `inspect.exe`, et au clavier seul.
- **DPI et fréquences** : écran 1 à 125 % et 144 Hz, écran 2 à 300 % et 59 Hz ; le launcher doit pouvoir s'ouvrir sur
  l'un ou l'autre ; rythme propre à chaque écran.

## 2. Mode banc (`--bench`)

Chaque implémentation rejoue le même scénario, par des événements **internes** (pas de souris ni de clavier simulés au
niveau du système, pour ne pas toucher à la session de l'utilisateur) :

1. 2 s de repos, launcher fermé.
2. 30 cycles : ouvrir ; taper `r`, `e`, `a` (150 ms d'écart) ; ↓ ↓ ↓ ; ouvrir le satellite ; l'interrompre à 100 ms
   (fermeture) ; le rouvrir ; Échap ; effacer ; fermer le launcher **avant la fin de son ouverture** au cycle pair.
3. 120 s de repos, launcher fermé ; puis 60 s de repos, launcher ouvert.

Sorties JSON identiques : horodatage de chaque image rendue par fenêtre (rendu terminé, et présentée quand la stack
le permet), latence événement → première image modifiée, et compteurs internes.

## 3. Mesures externes (identiques pour les trois)

Un outil séparé (`bench-probe`) mesure le processus de l'extérieur, toutes les secondes : temps CPU, mémoire privée,
working set, handles, objets GDI/USER, mémoire GPU locale et partagée par processus (compteurs PDH `GPU Process
Memory`), moteur GPU utilisé. Taille installée (exe + DLL), temps de démarrage à froid et à chaud.

10 lancements par candidat, ordre alterné, même machine, secteur, mêmes écrans. Médiane, dispersion, extrêmes.
Les sorties brutes sont versionnées.

## 4. Critères qualitatifs

| Critère | Comment |
|---|---|
| Coût d'implémentation | lignes de code par partie (scène, design system, plomberie Windows), temps passé, nombre de contournements natifs |
| Maintenabilité | lisibilité, séparation design system / scène, `unsafe` ou code natif à part, testabilité |
| Design system partagé | les jetons `DESIGN_TOKENS.json` sont-ils lus tels quels, ou recopiés ? un composant se réutilise-t-il ? |
| Fidélité au DS-01 | comparaison à l'échelle 1:1 avec les maquettes Launcher 01 à 04, aux deux DPI |
| Dépendances et licences | arbre des dépendances, licences, obligations de redistribution, vitalité du projet |
| Limitations Windows | ce que la stack ne permet pas (transparence, clic traversant, flou, UIA) et le contournement |
