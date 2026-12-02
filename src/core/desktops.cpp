#include "desktops.h"

#include <QUuid>
#include <QWinEventNotifier>

#include <windows.h>
#include <objbase.h>

namespace azuria {

namespace desktops {

QList<QByteArray> splitIds(const QByteArray &ids)
{
    QList<QByteArray> out;
    for (qsizetype i = 0; i + 16 <= ids.size(); i += 16)
        out << ids.mid(i, 16);
    return out;
}

int indexOf(const QList<QByteArray> &ids, const QByteArray &current)
{
    return int(ids.indexOf(current));
}

} // namespace desktops

namespace {

const wchar_t *kKey = L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";

QByteArray readBinary(HKEY key, const wchar_t *name)
{
    DWORD size = 0;
    if (RegQueryValueExW(key, name, nullptr, nullptr, nullptr, &size) != ERROR_SUCCESS || size == 0)
        return {};
    QByteArray out(int(size), Qt::Uninitialized);
    if (RegQueryValueExW(key, name, nullptr, nullptr, reinterpret_cast<BYTE *>(out.data()), &size) != ERROR_SUCCESS)
        return {};
    out.resize(int(size));
    return out;
}

QString desktopName(HKEY root, const QByteArray &id)
{
    GUID guid;
    memcpy(&guid, id.constData(), 16);
    wchar_t text[64];
    StringFromGUID2(guid, text, 64);
    const std::wstring sub = std::wstring(L"Desktops\\") + text;
    wchar_t name[256] = {};
    DWORD size = sizeof(name);
    if (RegGetValueW(root, sub.c_str(), L"Name", RRF_RT_REG_SZ, nullptr, name, &size) == ERROR_SUCCESS && name[0])
        return QString::fromWCharArray(name);
    return {};
}

} // namespace

DesktopsService::DesktopsService(QObject *parent) : QObject(parent)
{
    HKEY key = nullptr;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, kKey, 0, KEY_READ | KEY_NOTIFY, &key) == ERROR_SUCCESS) {
        m_key = key;
        m_event = CreateEventW(nullptr, FALSE, FALSE, nullptr);
        m_notifier = new QWinEventNotifier(m_event, this);
        connect(m_notifier, &QWinEventNotifier::activated, this, [this] {
            refresh();
            arm();
        });
        arm();
    }
    refresh();
}

DesktopsService::~DesktopsService()
{
    delete m_notifier;
    if (m_event)
        CloseHandle(static_cast<HANDLE>(m_event));
    if (m_key)
        RegCloseKey(static_cast<HKEY>(m_key));
}

void DesktopsService::arm()
{
    // Une notification par appel : on se réabonne après chaque changement. Les sous-clés comptent (noms).
    if (m_key)
        RegNotifyChangeKeyValue(static_cast<HKEY>(m_key), TRUE, REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME,
                                static_cast<HANDLE>(m_event), TRUE);
}

void DesktopsService::refresh()
{
    QStringList names;
    int current = 0;
    if (m_key) {
        HKEY key = static_cast<HKEY>(m_key);
        const QList<QByteArray> ids = desktops::splitIds(readBinary(key, L"VirtualDesktopIDs"));
        current = qMax(0, desktops::indexOf(ids, readBinary(key, L"CurrentVirtualDesktop")));
        for (int i = 0; i < ids.size(); ++i) {
            const QString name = desktopName(key, ids.at(i));
            names << (name.isEmpty() ? QStringLiteral("Bureau %1").arg(i + 1) : name);
        }
    }
    if (names.isEmpty())
        names << QStringLiteral("Bureau 1"); // un seul bureau : Windows n'écrit pas toujours la liste
    if (names == m_names && current == m_current)
        return;
    m_names = names;
    m_current = current;
    emit changed();
}

} // namespace azuria
