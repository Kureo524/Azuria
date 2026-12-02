#pragma once

#include <QObject>
#include <QString>

// Disposition clavier de la fenêtre au premier plan (elle est propre à chaque fil de chaque appli), pour la barre
// (docs/plan-refonte.md, phase 4). Suivie sans sondage : Windows prévient les fenêtres inscrites par
// RegisterShellHookWindow (API documentée, rien n'est chargé chez les autres) d'un changement de langue
// (HSHELL_LANGUAGE) et d'un changement de fenêtre active.
namespace azuria {

class KeyboardService : public QObject
{
    Q_OBJECT
    // Code court de la langue (« FR », « EN »…) et nom complet de la disposition.
    Q_PROPERTY(QString shortName READ shortName NOTIFY changed)
    Q_PROPERTY(QString name READ name NOTIFY changed)

public:
    explicit KeyboardService(QObject *parent = nullptr);
    ~KeyboardService() override;

    QString shortName() const { return m_short; }
    QString name() const { return m_name; }

    void refresh();

signals:
    void changed();

private:
    void *m_hwnd = nullptr;
    QString m_short;
    QString m_name;
};

} // namespace azuria
