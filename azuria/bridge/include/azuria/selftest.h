// Autotest du pont (fonctionnalité `selftest`) : ce qui n'existe qu'en C++. Absent du produit.
#pragma once

#include <QtCore/QAbstractItemModel>
#include <QtTest/QAbstractItemModelTester>

namespace azuria {

// Vérifie en continu la cohérence d'un modèle : signaux de lignes, index, rôles. La moindre erreur arrête le processus,
// et l'autotest, privé de rapport, échoue. Le testeur est un enfant du modèle : il meurt avec lui.
inline void attachModelTester(QAbstractItemModel *model)
{
    new QAbstractItemModelTester(model, QAbstractItemModelTester::FailureReportingMode::Fatal, model);
}

} // namespace azuria
