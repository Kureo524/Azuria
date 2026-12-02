#pragma once

#include <QObject>
#include <functional>

// Raccourcis clavier globaux d'Azuria (docs/plan-refonte.md §0.5 : « Hotkeys, hook bas niveau »). Un crochet
// clavier bas niveau (WH_KEYBOARD_LL, API documentée) : il tourne dans notre processus, sur notre fil principal,
// rien n'est chargé chez les autres (CLAUDE.md). Il est retiré devant un jeu (§0.2).
//
// Pour l'instant, un seul raccourci : Ctrl+Win+→ sur le dernier bureau en crée un nouveau (Windows ne fait rien
// dans ce cas), comme un espace de travail de plus chez Hyprland.
namespace azuria {

class Hotkeys : public QObject
{
    Q_OBJECT

public:
    // `shouldCreateDesktop` : vrai si Ctrl+Win+→ doit créer un bureau (on est sur le dernier, sous la limite).
    explicit Hotkeys(std::function<bool()> shouldCreateDesktop, QObject *parent = nullptr);
    ~Hotkeys() override;

    // Crochet posé ou retiré (devant un jeu : retiré).
    void setEnabled(bool enabled);

    // Appelé par le crochet. Vrai : la touche est gardée (Windows ne la voit pas).
    bool onKey(unsigned vk, bool down, bool injected);

private:
    std::function<bool()> m_shouldCreateDesktop;
    void *m_hook = nullptr;
};

} // namespace azuria
