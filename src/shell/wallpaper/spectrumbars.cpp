#include "spectrumbars.h"

#include <QSGFlatColorMaterial>
#include <QSGGeometryNode>

#include <algorithm>

SpectrumBars::SpectrumBars(QQuickItem *parent) : QQuickItem(parent)
{
    setFlag(ItemHasContents, true);
}

void SpectrumBars::setLevels(const QList<qreal> &levels)
{
    if (levels == m_levels)
        return;
    m_levels = levels;
    emit levelsChanged();
    update();
}

void SpectrumBars::setColor(const QColor &color)
{
    if (color == m_color)
        return;
    m_color = color;
    emit colorChanged();
    update();
}

void SpectrumBars::setSpacing(qreal spacing)
{
    if (qFuzzyCompare(spacing, m_spacing))
        return;
    m_spacing = spacing;
    emit spacingChanged();
    update();
}

QSGNode *SpectrumBars::updatePaintNode(QSGNode *oldNode, UpdatePaintNodeData *)
{
    const int n = int(m_levels.size());
    if (n == 0 || width() <= 0 || height() <= 0) {
        delete oldNode;
        return nullptr;
    }
    auto *node = static_cast<QSGGeometryNode *>(oldNode);
    if (!node) {
        node = new QSGGeometryNode;
        auto *geometry = new QSGGeometry(QSGGeometry::defaultAttributes_Point2D(), 0);
        geometry->setDrawingMode(QSGGeometry::DrawTriangles);
        node->setGeometry(geometry);
        node->setFlag(QSGNode::OwnsGeometry);
        node->setMaterial(new QSGFlatColorMaterial);
        node->setFlag(QSGNode::OwnsMaterial);
    }
    QSGGeometry *geometry = node->geometry();
    geometry->allocate(n * 6);
    QSGGeometry::Point2D *v = geometry->vertexDataAsPoint2D();
    const float barWidth = float(std::max(1.0, (width() - m_spacing * (n - 1)) / n));
    const float minHeight = 2.0f; // un trait au repos, pour que la rangée se lise
    for (int i = 0; i < n; ++i) {
        const float x0 = float(i * (barWidth + m_spacing));
        const float x1 = x0 + barWidth;
        const float h = std::max(minHeight, float(std::clamp(m_levels[i], 0.0, 1.0) * height()));
        const float y1 = float(height());
        const float y0 = y1 - h;
        v[i * 6 + 0].set(x0, y0);
        v[i * 6 + 1].set(x1, y0);
        v[i * 6 + 2].set(x0, y1);
        v[i * 6 + 3].set(x1, y0);
        v[i * 6 + 4].set(x1, y1);
        v[i * 6 + 5].set(x0, y1);
    }
    node->markDirty(QSGNode::DirtyGeometry);
    auto *material = static_cast<QSGFlatColorMaterial *>(node->material());
    if (material->color() != m_color) {
        material->setColor(m_color);
        node->markDirty(QSGNode::DirtyMaterial);
    }
    return node;
}
