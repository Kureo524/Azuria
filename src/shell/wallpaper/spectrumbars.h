#pragma once

#include <QColor>
#include <QList>
#include <QQuickItem>

// Barres du visualiseur du bureau : une seule géométrie (deux triangles par barre), couleur unie. Bien moins cher
// que 60 éléments Rectangle, et rien n'est redessiné tant que les niveaux ne changent pas.
class SpectrumBars : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(QList<qreal> levels READ levels WRITE setLevels NOTIFY levelsChanged)
    Q_PROPERTY(QColor color READ color WRITE setColor NOTIFY colorChanged)
    Q_PROPERTY(qreal spacing READ spacing WRITE setSpacing NOTIFY spacingChanged)

public:
    explicit SpectrumBars(QQuickItem *parent = nullptr);

    QList<qreal> levels() const { return m_levels; }
    void setLevels(const QList<qreal> &levels);
    QColor color() const { return m_color; }
    void setColor(const QColor &color);
    qreal spacing() const { return m_spacing; }
    void setSpacing(qreal spacing);

signals:
    void levelsChanged();
    void colorChanged();
    void spacingChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *) override;

private:
    QList<qreal> m_levels;
    QColor m_color = Qt::white;
    qreal m_spacing = 4;
};
