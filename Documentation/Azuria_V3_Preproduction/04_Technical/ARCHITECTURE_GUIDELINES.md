# Architecture technique proposée

## Choix de base
**Rust-first natif Windows (PROPOSÉ, à confirmer au jalon 0).** L'utilisateur privilégie Rust et accepte les dépendances existantes. La mémoire, la sûreté du code, les limites des API OS et la qualité du pipeline de rendu seront mesurées. C# est aussi capable d'excellentes performances et reste un candidat valable pour une couche UI si les preuves montrent un bénéfice ; le changement de langue n'est pas le remède automatique aux deux anciennes itérations.

Recommandation pour premier prototype : stable Rust + toolchain MSVC x64 + Cargo workspace + windows-rs (Win32/COM/DWM) pour core et intégration Windows. Choisir la couche UI après preuve, pas un framework arbitraire. Privilégier un rendu GPU natif, modèle retenu/declaratif avec primitives custom, accessibilité, mise en page, texte et animations. Comparer Slint (renderer et licence à vérifier) à une surface native contrôlée (DirectComposition + Direct2D/DirectWrite ou moteur GPU et gestion de fenêtre adaptée). Évaluer le coût d'écrire un framework UI à la main. Option C# WinUI/WPF pour UI si besoin démontré; Tauri/WebView2 relève d'un candidat de comparaison seulement (mesurer transparence, click-through, mémoire multi-WebView, focus et rendu). Qt Quick est possible mais le vécu précédent C++/Qt exige d'abord un diagnostic. Ne pas déduire une limite de Qt uniquement du précédent résultat artistique.

Ne pas figer la version exacte des crates ou d'un GPU backend dans ce dossier. Le jalon 0 documente et verrouille les versions testées, licence, maintenabilité et contraintes. Voir SOURCES_AND_SPIKES.md.

## Modèle de processus, à valider

- `azuria-session` : application normale par utilisateur. Orchestration de session, instance unique, état, raccourcis et panneaux. Utiliser une boucle UI native ; traiter les événements Windows et commandes sans blocage. Garder la gestion de fenêtres et l'UI sous une frontière testable.
- `azuria-core` : bibliothèque de logique pure, géométrie/splits/règles et décisions, commandes et états sérialisables. Tests unitaires et property-based sur la géométrie, pas de HWND dans le modèle.
- `azuria-platform-win` : adaptateur des API, découverte fenêtres/écrans, placements, launcher, wallpaper, audio, luminosité, startup, native shell. Isoler unsafe et COM. Documentation du thread/apartment, erreurs HRESULT, handles RAII. Pas de global mutable partagé incontrôlé.
- `azuria-ui` : surface renderer et design system, adaptation DPI, composants, transitions, focus, accessibilité et hit-tests transparents. UI reçoit un état cohérent, ne modifie pas directement le système sans intention explicite.
- `azuria-services` : providers modulaires de catalogue, images, commandes, notifications, clipboard, appareil, avec tâches annulables et cache borné ; modules internes au début. Pas besoin d'un processus par widget.
- `azuria-recovery` : processus ou mécanisme minimal de watchdog indépendant si le prototype prouve nécessaire, restaurer les éléments Windows touchés et libérer les hooks si crash. Test real kill/panne.
- `azuria-elevated` : auxiliaire séparé et élévation à la demande seulement si un besoin concret est prouvé. Pas un service admin permanent par défaut. GUI et session restent non élevées.
- `azuria-terminal` : option profil/config d'un terminal existant, ou processus distinct s'il faut un hôte custom. Interface stable vers shell.
- `azuria-overlay` futur : module séparé et activé volontairement. Contrat interne stable, pas de plugin arbitraire ni injection.

Les noms sont des suggestions de modules/crates, à simplifier selon l'architecture décidée. Un MVP peut être un exécutable avec plusieurs crates et workers. Séparer logique/test des détails système, limiter les coûts IPC. IPC versionné avec ACL SID utilisateur, validate payload et actions allowlist, timeouts/annulation, pas de commande arbitraire admin. Config validée et migration atomique, sauvegarde ancienne version, pas de privilège implicitement hérité. Si broker nécessaire, autoriser l'opération précise et afficher le consentement/UAC. Eviter une API d'exécution de code généraliste.

## Flux d'état
Événements OS et intents UI -> réducteur d'état -> diff de layout/commande -> adaptateur Windows -> confirmation/erreur -> état de rendu. HWND identifiés avec PID/lifetime et checks de validité. Reconciliation ponctuelle si événement perdu, pas de polling frame-by-frame. Batches Dedup/DeferWindowPos, éviter feedback loops entre événements et placement. Thread UI en priorité, traitement de découverte et I/O en worker. DWM reste le compositor du système.

État par moniteur : ID, bounds/work area/DPI, tree de tiling, fullscreen, focus, panneaux actifs. Un seul gestionnaire de raccourcis. Le gestionnaire de panneaux décide focus et fermeture de façon explicite (Win, Échap, clic extérieur). Animation retargetable depuis valeurs actuelles, horloge monotone. Filtres de règles application configurables.

## Architecture UI
Un composant par usage cohérent et bibliothèque commune. Panel host par moniteur ou surface adaptée au renderer, forme vectorielle construite et dessinée en un seul path (concavité continue), hit-testing précis afin que les zones transparentes ne capturent pas la souris. Surfaces distinctes pour fenêtres/panneaux flottants. Composition GPU et fallback opaque. Aucune overlay invisible plein écran qui capture les clics. Vérifier interaction des couches, z-order, DPI non entier, plein écran exclusif, transparence, UI Automation. Pas d'animation des HWND tiers via boucle qui saturerait le système ; previews temporaires et transitions visuelles à tester.

## Modèle de données
Config JSON/TOML versionnée dans AppData utilisateur, profils et overrides par moniteur, sauvegardes atomiques. Préférer fichiers simples ; SQLite si catalogue volumineux l'exige et après preuve. Cache images et index séparés des réglages. Logs bornés locaux, erreurs structurées. Pas de sauvegarde du layout de session par défaut.

## Réutilisation
Étudier GlazeWM et komorebi pour modèles de tiling et compatibilité, Windows Terminal/WezTerm pour terminal, fastfetch pour l'accueil. Les projets sont des pistes à auditer et non des dépendances autorisées d'avance. Vérifier licence au commit retenu, notice, attribution, obligations de redistribution et compatibilité avec projet public éventuel. Certaines licences peuvent limiter la redistribution ou usages commerciaux. Aucun copier-coller avant cette revue. Dépendances minimales, verrouillées, audit de vulnérabilités, pas de code provenant d'un dépôt non identifié.
