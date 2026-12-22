#include "selftest.h"

#include <QtTest/QAbstractItemModelTester>

void attachModelTester(QAbstractItemModel *model)
{
    new QAbstractItemModelTester(model, QAbstractItemModelTester::FailureReportingMode::Fatal, model);
}
