# Scène de référence DS-01 en Qt Quick (M0)

Cadre périphérique, launcher et satellite, dessinés par un petit design system piloté par un seul fichier de jetons.
But : vérifier la fidélité aux références, et prouver qu'une retouche artistique est rapide, précise et contrôlée.

**Pour la voir** : `build.cmd`, puis `out\ds01.exe` (Qt 6.10.3 dans le `PATH`).

| Touche | Effet |
|---|---|
| Ctrl+Espace | ouvre ou ferme le launcher |
| ↑ ↓, frappe, `>` | sélection, recherche, commandes |
| Menu ou Maj+F10, ou clic sur ••• | satellite |
| F2 | fond sombre ou clair |
| F3 | planche de tous les états |
| F4 | repères d'alignement |
| Ctrl+Q | quitter |

**Pour la retoucher** : laisser la scène ouverte, modifier `DESIGN_TOKENS.json`, enregistrer. Elle se met à jour en
direct. Puis `render.ps1` rend 12 états à 100, 125, 150 et 300 % et passe les contrôles.

## Ce qui empêche l'imprécision de la V2

1. **Une seule source** : aucun composant n'écrit de couleur, de rayon ou de durée en dur ; tout vient des jetons.
2. **Des axes communs** : titre, icônes, loupe et textes s'alignent sur les mêmes verticales, calculées une fois.
3. **Des contrôles automatiques** : 1 272 par rendu (12 états × 4 échelles). Alignements, grille de 4 DIP, contrastes,
   débordements, libellés coupés, **et pixels réellement dessinés**.

Ces contrôles ont d'abord été trop faibles, et c'est instructif : ils sont passés au vert sur une image où le cadre
n'était pas dessiné, et n'ont pas vu un écart de 6 DIP là où la charte en fixe 4. Les deux cas sont maintenant couverts.
Ils attrapent des règles écrites, pas une faute de goût.

## Les deux retouches

| | Retouche 1 : « plus doux, plus aéré » | Retouche 2 : revue artistique de Codex |
|---|---|---|
| Nature | demande jouée, 7 jetons et 1 composant | demande extérieure, une vingtaine de valeurs |
| Fichiers modifiés | 2 | 7 |
| Jetons visibles à l'écran | 167 ms après l'enregistrement | non mesuré |
| Compilation | 6 s | comprise ci-dessous |
| Rendu et contrôles | 15 s | **22 s en tout, jusqu'au vert** |
| Régressions | aucune | aucune |
| Avant / après | `captures/retouche-1.png` | `captures/retouche-2.png` |

Ces temps sont ceux de l'**outillage**. Le temps de réflexion et de saisie n'est pas compté : il dépend de la personne, et
une retouche faite par un agent ne dit rien de celle d'un humain. Le vrai test reste une demande du propriétaire.

`retouche.ps1` rejoue la première sur le commit indiqué dans le fichier.

## Trouvé en chemin

- **Jeton DS-01 d'origine** : le texte secondaire sur une ligne sélectionnée n'avait que 4,27:1 de contraste, sous les
  4,5:1 de la charte. Corrigé dans cette scène ; à reporter dans la charte si le propriétaire l'accepte.
- **Courbes** : le moteur `CurveRenderer` de Qt laisse une marche d'un pixel à côté des courbes. Remplacé pour le cadre par
  `GeometryRenderer` et un anticrénelage ×8, **dont le coût n'est pas mesuré**.
- **Bords** : au-delà de 100 %, un liseré du fond apparaissait au bord de l'écran. Le tracé déborde maintenant.

## Avis de Codex, et ce qui reste

Deux revues. La première a donné quatre réserves majeures ; la seconde en lève trois et juge la composition « suffisamment
aboutie pour servir de référence artistique ». Verdict : **GO sous réserves**. La réserve restante, la naissance du
satellite, a été corrigée ensuite (`captures/naissance.png`), sans nouvelle revue.

**La validation artistique appartient au propriétaire.** À juger par lui :

- la fluidité et l'inversion de l'animation du satellite : des images fixes ne les montrent pas ;
- la clarté des surfaces : Codex propose un peu plus clair (`#252D36`, satellite `#20272F`). Non appliqué, car cela
  change des jetons validés ;
- la police : Inter, sans comparaison avec Geist et Manrope.

Substituts : initiales à la place des icônes d'application, fond dessiné pour l'occasion. Non couverts : flou, verre
dépoli, écran à 200 %, lecteur d'écran. Chaque échelle est rendue par Qt, pas vue sur un écran physique à cette échelle.
