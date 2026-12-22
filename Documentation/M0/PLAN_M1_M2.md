# Plan de réalisation M1 et M2

> M1 lancé par le propriétaire le 19 décembre 2026. Les réserves du M0 sont suivies dans `Documentation/BACKLOG.md`. Il remplace le §12 du rapport M0. Le choix du cœur vient de
> l'ADR-0001. Pas de durée ni de date : rien de mesuré ne permet d'en donner une honnête.

## Règles communes

- Une PR par lot, depuis `dev` à jour, jamais empilée. Commits et titres simples, en anglais, sans mention d'agent.
- Chaque lot est livré avec ses tests et ses preuves, et passe trois relectures indépendantes : technique, recette et,
  s'il touche l'interface, design (charte, micro-design, ergonomie). Elles remplacent la revue Codex depuis le
  22 décembre 2026.
- Les spikes ne sont **pas** recopiés tels quels : leur logique pure et leurs tests sont repris, le reste est réécrit.
- Le code de production vit dans `azuria/`. Les dossiers V1 et V2 restent en place jusqu'à la fin de M1.

```
azuria/
  core/       logique pure : pavage, règles, commandes, état. Ni Qt, ni Windows.
  platform/   Windows : écrans, cadre, fenêtres, session, touches.
  bridge/     le pont avec Qt, et rien d'autre.
  ui/         QML : jetons, composants, panneaux.
  app/        exécutable, gardien, cycle de vie.
```

## M1 : une session réversible

| Lot | Contenu | Repris de | Terminé quand |
|---|---|---|---|
| 1.1 Socle | arbre `azuria/`, versions verrouillées, CI (cœur sans Qt, paquet, exécution sur une autre machine), inventaire des licences | S1-c | la CI produit un dossier qui tourne ailleurs |
| 1.2 Pont | `guard` partout, règle « l'état d'abord, les signaux ensuite », autotest | S1-c | les contrôles E1 à E5 passent sur le code de production |
| 1.3 Design system | jetons, composants, planche d'états, rendu et contrôles en CI | DS-01 | **scène validée par le propriétaire** |
| 1.4 Écrans et cadre | un cadre par écran, échelle et branchement à chaud, rien de dessiné au repos | S1-a, DS-01 | un cadre bien placé par écran à 125 % et 300 %, après branchement et débranchement à chaud, sans zone de clic résiduelle ni image au repos |
| 1.5 Session | barres masquées, gardien, raccourci de secours, état sur disque, **restauration indépendante** si Azuria et son gardien meurent | S3 | tous les essais S3, plus verrouillage, UAC, veille et deux écrans |
| 1.6 Touches | Ctrl+Alt+Espace toujours actif ; touche Windows en option, **désactivée par défaut** ; règles par application et par jeu | S3 | essais S3, et **League of Legends puis Valorant avec Vanguard actif** : état du crochet noté avant, pendant et après le jeu |
| 1.7 Premier panneau | launcher vide, attaché au cadre, sur le vrai bureau | DS-01, S1-c | comparé aux maquettes, clavier seul |
| 1.8 Configuration | fichier de l'utilisateur, versionné et migré | neuf | une ancienne version est migrée ; un fichier illisible est conservé et signalé |

**Ordre** : 1.1 d'abord. Puis, en parallèle, 1.2, 1.3 et les couches Windows de 1.4 et 1.5. Le cadre est intégré quand le
pont et les jetons sont prêts. 1.8 dès le socle, 1.6 après 1.5, 1.7 en dernier. Les essais de jeux, de veille et de présentation réelle se
préparent dès le début : ils dépendent du matériel et du propriétaire.

### Passage de M1 à M2

| Critère | Seuil |
|---|---|
| Réversibilité | état d'avant rendu sur 100 cycles lancer, quitter, tuer ; gardien tué ; Explorateur redémarré ; veille ; écran débranché |
| Repos, session complète, 5 × 120 s | aucune image ; CPU médian ≤ 0,1 % d'un cœur, max ≤ 0,5 % |
| Mémoire, tous processus d'Azuria | < 180 Mio au repos ; sur une heure, médiane des 10 dernières minutes comparée à celle des 10 premières, tolérance **à fixer avant l'essai** |
| Jeux | League of Legends et Valorant se lancent et se jouent, Vanguard actif |
| Fluidité affichée | mesurée par présentation réelle (PresentMon ou ETW), par écran ; scénarios, percentiles et seuils **à fixer avant l'essai** |
| Validation | GO des relectures technique, recette et design, et le propriétaire sur son écran |

**Point dur connu** : la surveillance des règles de touches coûte jusqu'à 0,5 % d'un cœur dans le spike, donc cinq fois le
budget. À résoudre en 1.6 : lister les processus moins souvent, et réagir aux événements.

## M2 : le pavage

| Lot | Contenu | Repris de | Terminé quand |
|---|---|---|---|
| 2.1 Arbre | coupes, ratios, tailles minimales, repli flottant | S2 | 20 000 bureaux reproductibles de 1 à 8 fenêtres, graine conservée, aucun invariant violé |
| 2.2 Découverte | classement des fenêtres, événements, règles par application | S2 | fenêtres élevées laissées en place, sans erreur |
| 2.3 Placement | asynchrone, vérifié à l'écran, minimum appris puis oublié | S2 | les 13 scénarios S2, plus trois tests : bouton « Fermer » atteignable, mesure après la dernière convergence, fenêtre immobile bien classée |
| 2.4 Gestes | glisser, échanger, changer un ratio, aperçu avant dépôt | spec | l'exemple validé de la spec fonctionne |
| 2.5 États | plein écran, maximisation, réduction, retour logique | spec | un jeu en plein écran n'a ni cadre ni zone active |
| 2.6 Plusieurs écrans | une zone par écran, échelles différentes, débranchement | spec | 59 et 144 Hz, 125 et 300 % ensemble |

**Ordre** : 2.1 et 2.2 en parallèle, puis 2.3, puis 2.4 à 2.6.

### Passage de M2 à M3

- 1, 2, 3 et 8 fenêtres avec l'Explorateur, Rider, Firefox, Unity et Unreal, **sur la session du propriétaire et avec son
  accord**, car cela déplace ses fenêtres.
- Aucune oscillation, aucun vol de focus, aucun débordement involontaire.
- Clavier seul, Narrateur et IME vérifiés sur les panneaux livrés.
- Glisser S4 rejoué à la main depuis l'Explorateur, journal conservé. L'Overview du produit est un lot de M4.

## Risques à traiter tôt

| Risque | Où | Parade |
|---|---|---|
| Vanguard réagit au crochet clavier | 1.6 | essai réel avant toute release ; Ctrl+Alt+Espace ne dépend d'aucun crochet |
| Pont abandonné ou bloquant une version de Qt | 1.2 | procédure de sortie écrite dans le README de S1-c |
| Coût de l'anticrénelage ×8 du cadre | 1.4 | le mesurer avant de le garder |
| Azuria et son gardien tués ensemble | 1.5 | un moyen indépendant des deux (backlog, R2) |
| Pointes de CPU au repos côté Rust, sans cause connue | 1.2 | les reproduire et les expliquer avant de passer M1 |
| Nouveau PC à 16 Go | fin de M1 | refaire les mesures dessus |
| Licence du dépôt non choisie | avant toute release | décision du propriétaire |
