# Index des références et niveau d'autorité

Le dossier regroupe les références retenues pour Azuria V3 et des maquettes neutres reconstruites à partir des prototypes discutés. Les PNG peuvent être lus immédiatement par Claude/Codex. Les SVG correspondant aux maquettes sont éditables. Ils donnent une vue à l'échelle 1920 × 1080 ou une composition illustrative, sans effets sophistiqués. Les placeholders d'icône, wallpaper, données, formats et dimensions sont signalés et ne constituent pas des assets définitifs.

## Références principales

| Fichier | Niveau retenu | Ce que Claude doit en tirer | Ce qu'il ne doit pas recopier |
|---|---|---|---|
| [Desktop/01_Tiling_composition.png](Desktop/01_Tiling_composition.png) | Reconstruction d'une intention validée | Cadre unique, gaps wallpaper, 3 fenêtres dynamiques | Contenu des apps, palette du wallpaper schématique, dimensions exactes |
| [QuickControls/01_Iteration06.png](QuickControls/01_Iteration06.png) | **Rendu validé** | Panneau droit étroit, deux jauges empilées et symétriques, terminal en verre | Violet saturé, défauts de jonction, texte déformé, éventuels détails de rendu |
| [QuickControls/02_Composition_jauges.png](QuickControls/02_Composition_jauges.png) | Composition reconstruite | Volume depuis le haut vers centre, luminosité depuis bas vers centre | Icônes de démonstration et épaisseurs provisoires |
| [Launcher/01_Favoris_composition.png](Launcher/01_Favoris_composition.png) | Composition reconstruite du dernier prototype | Liste compacte, nom + description, trois points, recherche + Commandes sans bouton isolé | Icônes abrégées, police et captures fictives |
| [Launcher/02_Recherche_composition.png](Launcher/02_Recherche_composition.png) | Composition reconstruite | Recherche élargie, Commandes disparaît, jeu/provider dans description | Résultats illustratifs, pas une liste de jeux réels installés |
| [Launcher/03_Commandes_composition.png](Launcher/03_Commandes_composition.png) | Composition reconstruite | Préfixe >, liste d'actions, même ancrage de saisie | Les commandes futures ne sont pas toutes livrées en V1 |
| [Launcher/04_Satellite_composition.png](Launcher/04_Satellite_composition.png) | Composition reconstruite, état final de l'interaction validée | Surface d'actions indépendante, gap, contexte Rider non ambigu | Le prototype était animé mécaniquement : mouvement réel à créer organiquement. Pas de sous-slot, pas d'extension du launcher |
| [Wallpaper/01_Rendu_valide.png](Wallpaper/01_Rendu_valide.png) | **Rendu validé avec réserves** | Accordéon oblique, largeur variable, intégration sans conteneur | Glow, losanges, teinte synthwave, variation de hauteur, commandes de type barre Windows |
| [Wallpaper/02_Composition_sans_conteneur.png](Wallpaper/02_Composition_sans_conteneur.png) | Reconstruction de la géométrie validée | Hauteur/gaps/angles constants, labels discrets, emplacement bas | Images factices, palette temporaire |
| [Display/01_Rendu_valide.png](Display/01_Rendu_valide.png) | **Dernier rendu retenu** | Deux surfaces flottantes, couleur/ambiance plus froide et sobre, grand espace négatif | Artefacts IA, bordures et effets trop forts, textes/paddings, valeurs de l'exemple |
| [Display/02_Composition_viewport_inspector.png](Display/02_Composition_viewport_inspector.png) | Composition reconstruite | Ensemble centré env. 65 % × 57 %, viewport gauche et inspecteur vertical, recadrage et petit gap écran | Taille fixe en toutes circonstances, grilles et labels de démonstration |
| [Terminal/01_Composition_accueil.png](Terminal/01_Composition_accueil.png) | Reconstruction de la dernière composition validée | Accueil ASCII/Unicode compact, infos à gauche/à droite du logo, prompt juste dessous, zone de travail libre | Logo placeholder, données factices, verre seulement suggéré, texte de démo |
| [Branding/01_Noyau_reference.png](Branding/01_Noyau_reference.png) | **Logo A — Noyau validé** | Tracé, proportions et identité ; crop exact du quadrant approuvé | Titre A-Noyau et légende de la planche ne sont pas le logotype |
| [Branding/02_Embleme_initial.png](Branding/02_Embleme_initial.png) | Référence secondaire d'origine | Agrandissement conceptuel du langage du logo | En cas de divergence avec Noyau, le 01 prime |

Les images d'origine de l'itération 06, du dernier sélecteur Wallpaper, du dernier Display et de la recherche Branding ont été récupérées et vérifiées. Le logo A est un recadrage sans redessin de la planche de variantes. Les autres prototypes de composition existaient sous forme d'interfaces interactives dans la conversation, et ont été reconstruits à partir des décisions (aucun screenshot original de ces prototypes n'est revendiqué). Les maquettes reconstruites sont des guides de placement, pas une validation pixel à pixel ni une nouvelle identité.

## Références d'ambiance et source de vérité

- Pour la palette et l'ambiance **Display/01** est le rendu le plus proche de la vision finale ; pour l'effet de verre terminal **QuickControls/01** illustre le flou recherché.
- Les teintes et effets de Wallpaper/01 sont trop prononcés. Garder la géométrie et l'interaction.
- Références originales issues des générations de la conversation, utilisées ici pour étude interne. Les icônes de produit doivent être récupérées via le système ou un set compatible. Les images de fond des mockups ne doivent pas être embarquées comme wallpapers produit sans validation.
- Les générations rejetées (ancien Wallpaper avec conteneur/barre Windows, précédent Display trop grand et synthwave, rendu terminal à logo géant et effets, logos B–F, essais ASCII trompeurs) sont exclues.
- Les rendus des anciens shells n'ont pas été inclus, car ils ne fixent pas la cible et la copie locale du dépôt doit servir à l'audit M0.

En cas d'incohérence : charte graphique et DS → specs fonctionnelles → maquettes de composition → rendus d'ambiance. Le code et les captures du résultat final doivent être évalués par Claude, Codex et Kureo524 en gardant cette hiérarchie. Les choix colorimétriques définitifs, fontes et contraintes du renderer restent à calibrer.
