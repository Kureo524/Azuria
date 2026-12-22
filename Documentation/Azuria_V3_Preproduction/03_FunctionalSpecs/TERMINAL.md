# Terminal

## Intention validée
Terminal quotidien CMD, PowerShell et profils supplémentaires si utiles (WSL, Git Bash). Surcouche graphique du terminal, processus et commandes natifs conservés. Claude Code doit fonctionner de façon fiable, y compris son TUI, scrollback, couleurs et redimensionnement. Pas de simulateur de commande.

- Fenêtre arrondie en tiling ou redimensionnable, chrome compact et onglets. Pas de barre décorative permanente. Max plein écran sans arrondi.
- Verre dépoli sombre et désaturé, transparence plus prononcée que sur autres panneaux, wallpaper flouté visible. Texte net. Seule la matière de fenêtre reçoit le travail de shader, léger détail sur le bord. Aucune lueur dans le texte ni illustration GPU dans l'accueil.
- Prompt deux lignes simple par défaut (proposé) : chemin et branche Git, puis chevron et curseur. Couleurs syntaxiques pastel. Variantes single-line et segmentée possibles, sans trop de blocs. Statut Git calculé de manière asynchrone / cache, éviter latence dans grands dépôts.
- À chaque nouvelle session interactive : sortie type fastfetch, logo Azuria en caractères ASCII/Unicode à gauche, données système compactes à droite (utilisateur, OS, CPU, GPU, mémoire, écrans, shell, version). Pas de composant graphique indépendant, pas d'image ni glow. Contenu en haut à gauche, défile comme toute sortie. Occupe au maximum ~50 % de la hauteur utile d'une fenêtre standard. Sur petite fenêtre, réduire champs/compact ou désactiver logo. Ne pas injecter l'accueil dans scripts non interactifs / sorties machine. Désactivable, commande dédiée pour le réafficher.
- Police monospace confortable et tests glyphes. Le logo officiel A Noyau est validé. Conversion terminal encore ouverte : approche Braille Unicode à partir du tracé final, 10–12 lignes max initialement. Comparer à une version low resolution. Ne pas modifier le logo officiel. Le fichier composition montre un placeholder local, volontairement signalé.

## Stratégie de réalisation
Préférer une base de terminal existante ou un profil thématisé (Windows Terminal en premier, WezTerm ou autre si justifié) pour compatibilité TUI et productivité. Si impossible d'atteindre la DA ou l'intégration, prototype séparé de moteur VT + ConPTY, évaluer bibliothèque existante et coût. Ne pas réinventer l'émulation VT à la main. Pas de lancement systématique en administrateur.

## Critères
Ouvrir rapidement, session interactif/non-interactif, Claude Code et Codex CLI, git, caractères accentués Unicode, copier-coller, sélection, scrollback, resize et split/onglets selon backend, restauration de clavier/focus. Vérifier contraste sur fonds clairs et sombres, test sur écran haute fréquence. Accueil ne ralentit pas le prompt de façon visible. Données système obtenues dynamiquement, pas de valeurs figées des exemples.
