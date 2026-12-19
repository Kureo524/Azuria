#include "catalog.h"

#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

static QString fold(const QString &s)
{
    QString out;
    for (QChar c : s.normalized(QString::NormalizationForm_D))
        if (c.category() != QChar::Mark_NonSpacing)
            out += c.toLower();
    return out;
}

Catalog::Catalog(const QString &path, QObject *parent) : QAbstractListModel(parent)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly))
        qFatal("catalogue introuvable : %s", qPrintable(path));
    const auto entries = QJsonDocument::fromJson(file.readAll()).object().value("entries").toArray();
    for (const auto &v : entries) {
        const auto o = v.toObject();
        m_all.push_back({o["name"].toString(), o["description"].toString(), o["icon"].toString(),
                         o["kind"].toString(), fold(o["name"].toString())});
    }
    // Favoris de la maquette Launcher 01.
    for (const QString &name : {u"Rider"_qs, u"Firefox"_qs, u"Azuria"_qs, u"PowerShell"_qs})
        for (int i = 0; i < m_all.size(); ++i)
            if (m_all[i].name == name)
                m_favorites.push_back(i);
    m_rows = m_favorites;
}

int Catalog::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_rows.size());
}

QVariant Catalog::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_rows.size())
        return {};
    const Entry &e = m_all[m_rows[index.row()]];
    switch (role) {
    case NameRole: return e.name;
    case DescriptionRole: return e.description;
    case IconRole: return e.icon;
    case KindRole: return e.kind;
    case FavoriteRole: return m_favorites.contains(m_rows[index.row()]);
    }
    return {};
}

QHash<int, QByteArray> Catalog::roleNames() const
{
    return {{NameRole, "name"}, {DescriptionRole, "description"}, {IconRole, "icon"}, {KindRole, "kind"},
            {FavoriteRole, "favorite"}};
}

void Catalog::setQuery(const QString &query)
{
    if (query == m_query)
        return;
    m_query = query;
    const QString q = fold(query.trimmed());
    QVector<int> prefix, inside;
    if (q.isEmpty()) {
        prefix = m_favorites;
    } else {
        for (int i = 0; i < m_all.size(); ++i) {
            const int at = m_all[i].folded.indexOf(q);
            if (at == 0)
                prefix.push_back(i);
            else if (at > 0)
                inside.push_back(i);
        }
    }
    beginResetModel();
    m_rows = prefix + inside;
    endResetModel();
    emit queryChanged();
    emit countChanged();
}

QVariantMap Catalog::get(int row) const
{
    if (row < 0 || row >= m_rows.size())
        return {};
    const Entry &e = m_all[m_rows[row]];
    return {{"name", e.name}, {"description", e.description}, {"icon", e.icon}, {"kind", e.kind},
            {"favorite", m_favorites.contains(m_rows[row])}};
}

bool Catalog::toggleFavorite(int row)
{
    if (row < 0 || row >= m_rows.size()) {
        setErrorText(u"aucun élément à la ligne %1"_qs.arg(row));
        return false;
    }
    setErrorText({});
    const int id = m_rows[row];
    if (!m_favorites.removeOne(id))
        m_favorites.push_back(id);
    if (!m_query.trimmed().isEmpty()) {
        emit dataChanged(index(row), index(row), {FavoriteRole});
        return true;
    }
    // Requête vide : la liste affichée est celle des favoris, l'élément vient d'en sortir.
    beginRemoveRows({}, row, row);
    m_rows.removeAt(row);
    endRemoveRows();
    emit countChanged();
    return true;
}

void Catalog::setErrorText(const QString &text)
{
    if (text == m_errorText)
        return;
    m_errorText = text;
    emit errorTextChanged();
}
