# DS-01 — Design system

**Socle validé, valeurs numériques de départ proposées.** Centraliser les valeurs de `DESIGN_TOKENS.json` dans une seule source versionnée. Convertir les unités logiques selon le DPI. Prévisualiser les compositions à plusieurs DPI et résolutions. Les dimensions s'adaptent au contenu, aux petites fenêtres et aux options d'accessibilité.

## Grille et proportions

Base 4 DIP. Échelle 4 / 8 / 12 / 16 / 20 / 24 / 32 / 48. Contrôles avec padding horizontal 12, panneaux compacts 20, standards 24. Les espaces entre groupes sont supérieurs à ceux entre éléments liés. Éviter les espacements accidentels et laisser une zone d'interaction confortable. Le cadre et les gaps de fenêtres utilisent des valeurs propres (6/8 DIP proposées) configurables. Cadre et gap sont distincts.

Rayons de départ : détails 4, contrôles 6, panneaux 12, fenêtres 16. Les applications externes dépendent des rayons DWM accessibles. Les parallélogrammes Wallpaper ont un rayon modéré constant. Les coins des panneaux attachés au cadre comportent aussi une courbure concave. Un seul tracé continu, sans superposition carrée, joint ou décrochement.

## Palette

Voir tokens. Surfaces obsidienne, graphite, ardoise et acier. Texte primaire clair, secondaire gris bleuté et tertiaire lisible. États fonctionnels désaturés. Les valeurs sont à tester en conditions de transparence : viser au moins 4,5:1 pour texte normal, 3:1 pour gros texte et repères d'état. Ne pas s'appuyer uniquement sur la couleur.

## Typographie

Interface : comparer Inter, Geist, Manrope puis retenir une famille. Terminal : comparer JetBrains Mono et Iosevka, tester les glyphes, ligatures, fallback Unicode, Braille, rendu ClearType/antialiasing avec transparence, alignement des cellules.
- Titre panneau 16 DIP / medium.
- Nom de résultat 14 DIP / medium.
- Texte standard 14 DIP / regular.
- Description 12 DIP / regular.
- Informations 11 DIP / regular, à réserver au secondaire.
- Terminal 13–14 DIP / regular, interligne indicatif ×1,4, marges 16–20 DIP.
- Le texte en majuscules et le letterspacing servent seulement à des usages identifiés (branding).
- Chiffres tabulaires pour données qui évoluent. Pas de troncature des valeurs essentielles. Ellipse et tooltip si nom long.

## Matériaux

M01 mat (opacité 1), M02 translucide (~0,84), M03 verre dépoli (~0,52 en couche colorée, flou et teinte à adapter). Ce sont des valeurs initiales et non une prescription de l'opacité réelle DWM. Éviter la transparence sur les zones qui exigent un contraste fort. Cas lumineux, sombre et jeu à valider. Donner un fallback opaque pour batteries, performances et accessibilité.

## Catalogue de composants

Construire une galerie de composants de référence avant de polir chaque module. État normal, hover, pressed, focus clavier, sélection, disabled, erreur et chargement doivent être testables. Pas de fond permanent pour un résultat de recherche. Le hover révèle une surface légère. La sélection clavier reste identifiable même hors survol.

| Composant | Règle |
|---|---|
| Entry / slot | 52 DIP de haut initialement, icône 28–32 DIP, 12 DIP d'écart, deux lignes 14/12, 4 DIP max entre entrées ; options alignées à droite |
| Search | Loupe intégrée à la zone de saisie, espace ~16 DIP entre loupe et texte ; focus clair ; raccourci > Commandes sans bordure individuelle, visible uniquement à vide |
| Icon button | Zone cliquable suffisante même si l'icône est petite. Tooltip retardé, accessible au clavier |
| Button | Priorité d'action explicite via teinte et contrastes, surface neutre au repos pour actions secondaires |
| Dropdown | Même largeur dans un inspecteur, label séparé au-dessus, valeur et chevron alignés, liste limitée/scroll, navigation clavier |
| Slider | Track et fill nets, thumb éventuel discret, valeur lisible, drag et clavier, hover/pressed. Variantes adaptées au module, pas de style par écran |
| QuickControls sliders | Variante verticale double symétrique validée, cf. spécification |
| Toggle / checkbox | État explicite, label cliquable, dimensions identiques entre usages |
| Tooltip | Information additionnelle, non bloquante, délai/focus, éviter les tooltips qui couvrent leur cible |
| Context menu | Surface rectangulaire indépendante, compacte. Actions adaptées au contexte. Danger séparé, peu de couleur |
| Panel | Attaché organiquement au cadre ou flottant. Padding partagé, aucune bordure double |
| Notification | En haut à droite, compacte, identité app, texte limité, actions lisibles, historique |
| Viewport/Inspector | Séparation fonctionnelle, cadrage, zoom, contrôles étroits ; même hauteur, gap constant |
| Gallery wallpaper | Parallélogrammes arrondis, largeur animée, hauteur et inclinaison constantes |
| Terminal | Chrome discret, onglets sobres, contenu monospace ; verre uniquement sur fenêtre |

## Motion

Durées initiales : hover 90 ms, sélection 120 ms, contextuel 180–250 ms, panneau 250 ms, morphing 280 ms, wallpaper 300 ms, workspace 350 ms si réalisable. Courbes rapides et fluides (ease-out et easing adapté à l'inversion). Ne pas faire rebondir la géométrie sans raison. Les courbes de jonction sont calculées ; la matière ne se décompose pas en morceaux.

- Commencer à rendre immédiatement ; pas de délai inutile hors hover intentionnel.
- Interrompre, retargeter et inverser depuis l'état courant. Une animation par propriété, aucune queue qui s'accumule.
- Arrêter les ticks et rendus lorsque les pixels sont statiques.
- Respecter le mode réduction des animations et les paramètres de l'utilisateur.
- Le satellite du launcher naît des trois points qui se déplacent hors du panneau et s'étendent en surface indépendante. Prototype précédent illustratif. Une métamorphose organique est l'intention réelle.
- La galerie Wallpaper redistribue les largeurs en conservant les interstices, et le fond fait une transition indépendante.

## Vérification micro-design

Comparer à l'échelle réelle : marges symétriques (ou asymétrie voulue), ligne de base, icônes alignées optiquement, espaces entre loupe et texte, couleur/contraste, absence de clipping et d'éléments hors panneau, labels longs, focus, scroll, transitions, hitboxes. Un bon rendu macro ne compense pas une mauvaise précision interne. Un composant standard premium est préférable à une forme originale mal résolue.
