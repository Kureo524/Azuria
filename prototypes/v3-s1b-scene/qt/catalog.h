#pragma once

#include <QAbstractListModel>
#include <QVector>

// Catalogue partagé (shared/catalog.json), filtré à chaque frappe : préfixe d'abord, puis sous-chaîne,
// insensible à la casse et aux accents. Requête vide = favoris.
class Catalog : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QString query READ query WRITE setQuery NOTIFY queryChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(QString errorText READ errorText NOTIFY errorTextChanged)

public:
    enum Roles { NameRole = Qt::UserRole + 1, DescriptionRole, IconRole, KindRole, FavoriteRole };

    explicit Catalog(const QString &path, QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString query() const { return m_query; }
    void setQuery(const QString &query);
    int count() const { return int(m_rows.size()); }

    QString errorText() const { return m_errorText; }

    Q_INVOKABLE QVariantMap get(int row) const;
    Q_INVOKABLE bool toggleFavorite(int row);

signals:
    void queryChanged();
    void countChanged();
    void errorTextChanged();

private:
    void setErrorText(const QString &text);
    struct Entry {
        QString name, description, icon, kind, folded;
    };
    QVector<Entry> m_all;
    QVector<int> m_rows;
    QVector<int> m_favorites;
    QString m_query;
    QString m_errorText;
};
