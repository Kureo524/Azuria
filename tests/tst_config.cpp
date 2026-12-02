#include <QFile>
#include <QJsonDocument>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QTest>

#include "config.h"

using namespace azuria;

namespace {

void write(const QString &path, const QByteArray &content)
{
    QFile f(path);
    QVERIFY(f.open(QIODevice::WriteOnly | QIODevice::Truncate));
    f.write(content);
}

} // namespace

class TestConfig : public QObject
{
    Q_OBJECT

private slots:
    void missingFileIsCreatedWithDefaults()
    {
        QTemporaryDir dir;
        const QString path = dir.filePath("Azuria/shell.json");
        Config config(path);
        config.load();
        QVERIFY(QFile::exists(path));
        QCOMPARE(config.values(), Config::defaults());
        QCOMPARE(config.value("appearance.variant").toString(), QStringLiteral("tonalSpot"));
        QCOMPARE(config.value("border.thickness").toInt(), 10);
        QVERIFY(!config.value("n.existe.pas").isValid());
        QVERIFY(config.warnings().isEmpty());
    }

    void userValuesOverrideDefaults()
    {
        QStringList warnings;
        const QJsonObject user = QJsonDocument::fromJson(
            R"({"appearance": {"variant": "vibrant", "anim": {"scale": 0.5}}})").object();
        const QJsonObject merged = Config::merge(Config::defaults(), user, &warnings);
        QVERIFY(warnings.isEmpty());
        QCOMPARE(merged.value("appearance").toObject().value("variant").toString(), QStringLiteral("vibrant"));
        QCOMPARE(merged.value("appearance").toObject().value("anim").toObject().value("scale").toDouble(), 0.5);
        // Les clés non données gardent leur valeur par défaut.
        QCOMPARE(merged.value("appearance").toObject().value("mode").toString(), QStringLiteral("dark"));
    }

    void wrongTypesAndUnknownKeysAreReported()
    {
        QStringList warnings;
        const QJsonObject user = QJsonDocument::fromJson(
            R"({"border": {"thickness": "épais"}, "inconnu": 1})").object();
        const QJsonObject merged = Config::merge(Config::defaults(), user, &warnings);
        QCOMPARE(merged.value("border").toObject().value("thickness").toInt(), 10);
        QCOMPARE(warnings.size(), 2);
        QVERIFY(warnings.join('\n').contains("border.thickness"));
        QVERIFY(warnings.join('\n').contains("inconnu"));
    }

    void invalidJsonFallsBackToDefaults()
    {
        QTemporaryDir dir;
        const QString path = dir.filePath("shell.json");
        write(path, "{ pas du json ");
        Config config(path);
        config.load();
        QCOMPARE(config.values(), Config::defaults());
        QCOMPARE(config.warnings().size(), 1);
    }

    void setValueWritesAndReloads()
    {
        QTemporaryDir dir;
        const QString path = dir.filePath("shell.json");
        Config config(path);
        config.load();
        QSignalSpy changed(&config, &Config::changed);
        QVERIFY(config.setValue("appearance.mode", "light"));
        QCOMPARE(config.value("appearance.mode").toString(), QStringLiteral("light"));
        QCOMPARE(changed.count(), 1);
    }

    // Une modification faite par un éditeur est relue à chaud.
    void externalEditIsReloaded()
    {
        QTemporaryDir dir;
        const QString path = dir.filePath("shell.json");
        Config config(path);
        config.load();
        QSignalSpy changed(&config, &Config::changed);
        write(path, R"({"appearance": {"variant": "rainbow"}})");
        QVERIFY(changed.wait(3000));
        QCOMPARE(config.value("appearance.variant").toString(), QStringLiteral("rainbow"));
    }

    // Reprise des réglages de l'ancien shell C# (settings.json dans le même dossier).
    void legacySettingsAreImported()
    {
        QTemporaryDir dir;
        write(dir.filePath("settings.json"), R"({"Accent": "amethyst", "Tiling": false, "FocusFollowsMouse": false})");
        Config config(dir.filePath("shell.json"));
        config.load();
        QCOMPARE(config.value("tiling.enabled").toBool(), false);
        QCOMPARE(config.value("tiling.focusFollowsMouse").toBool(), false);
    }
};

QTEST_GUILESS_MAIN(TestConfig)
#include "tst_config.moc"
