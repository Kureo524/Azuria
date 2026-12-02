#include "wallpaper.h"
#include "desktop.h"

#include <QCoreApplication>
#include <QCryptographicHash>
#include <QDir>
#include <QElapsedTimer>
#include <QFileInfo>
#include <QImage>
#include <QImageReader>
#include <QPointer>
#include <QRandomGenerator>
#include <QStandardPaths>
#include <QThreadPool>
#include <QUrl>

#include <windows.h>
#include <shobjidl.h>
#include <objectarray.h>
#include <servprov.h>
#include <winstring.h>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Storage.h>
#include <winrt/Windows.System.UserProfile.h>

#include <string>
#include <thread>
#include <utility>

namespace azuria {

namespace wallpaper {

QString folder(const QString &configured)
{
    if (!configured.isEmpty())
        return QDir(configured).exists() ? QDir(configured).absolutePath() : QString();
    const QString pictures = QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
    for (const QString &name : {QStringLiteral("Wallpapers"), QStringLiteral("Wallpaper")}) {
        const QDir dir(pictures + u'/' + name);
        if (dir.exists())
            return dir.absolutePath();
    }
    return {};
}

QStringList list(const QString &folder)
{
    QStringList out;
    if (folder.isEmpty())
        return out;
    const auto files = QDir(folder).entryInfoList({QStringLiteral("*.png"), QStringLiteral("*.jpg"),
                                                   QStringLiteral("*.jpeg"), QStringLiteral("*.webp"),
                                                   QStringLiteral("*.bmp")},
                                                  QDir::Files, QDir::Name | QDir::IgnoreCase);
    for (const QFileInfo &f : files)
        out << QDir::toNativeSeparators(f.absoluteFilePath());
    return out;
}

QString thumbnailFile(const QString &cacheDir, const QString &path, const QDateTime &modified, qint64 size)
{
    QCryptographicHash hash(QCryptographicHash::Sha1);
    hash.addData(QStringLiteral("%1|%2|%3|thumb-320-v1")
                     .arg(QDir::toNativeSeparators(path).toLower())
                     .arg(modified.toMSecsSinceEpoch())
                     .arg(size)
                     .toUtf8());
    return cacheDir + u'/' + QString::fromLatin1(hash.result().toHex()) + QStringLiteral(".jpg");
}

} // namespace wallpaper

namespace {

// --- Bureaux virtuels : le fond de TOUS les bureaux ---------------------------------------------------------------
// IDesktopWallpaper (documenté) ne change que le bureau courant ; les autres gardent leur fond, et c'est lui que
// Windows montre pendant Ctrl+Win+flèche. Le réglage « tous les bureaux » des Paramètres passe par
// IVirtualDesktopManagerInternal (service de l'Explorateur, non documenté) : un appel COM vers l'Explorateur, rien
// n'y est chargé. Identifiant et ordre des méthodes de Windows 11 24H2+, tels que publiés par le projet MIT
// MScholtes/VirtualDesktop (validé en phase 0). Si l'interface n'est pas trouvée, on s'en passe.
const CLSID kImmersiveShell = {0xC2F03A33, 0x21F5, 0x47FA, {0xB4, 0xBB, 0x15, 0x63, 0x62, 0xA2, 0xF2, 0x39}};
const GUID kSidVdmInternal = {0xC5E0CDCA, 0x7B6E, 0x41B2, {0x9F, 0xC4, 0xD9, 0x39, 0x75, 0xCC, 0x46, 0x7B}};
const IID kIidVdmInternal24H2 = {0x53F5CA0B, 0x158F, 0x4124, {0x90, 0x0C, 0x05, 0x71, 0x58, 0x06, 0x0B, 0x27}};
constexpr int kSlotUpdateWallpaperForAll = 18;

bool setWallpaperForAllDesktops(const std::wstring &path)
{
    IServiceProvider *shell = nullptr;
    if (FAILED(CoCreateInstance(kImmersiveShell, nullptr, CLSCTX_LOCAL_SERVER, IID_PPV_ARGS(&shell))))
        return false;
    IUnknown *vdm = nullptr;
    const HRESULT found = shell->QueryService(kSidVdmInternal, kIidVdmInternal24H2, reinterpret_cast<void **>(&vdm));
    shell->Release();
    if (FAILED(found) || !vdm)
        return false;
    HSTRING str = nullptr;
    HRESULT hr = WindowsCreateString(path.c_str(), UINT32(path.size()), &str);
    if (SUCCEEDED(hr)) {
        using Fn = HRESULT(STDMETHODCALLTYPE *)(IUnknown *, HSTRING);
        hr = reinterpret_cast<Fn>((*reinterpret_cast<void ***>(vdm))[kSlotUpdateWallpaperForAll])(vdm, str);
        WindowsDeleteString(str);
    }
    vdm->Release();
    return SUCCEEDED(hr);
}

// Windows 11 garde aussi un fond par bureau virtuel dans le registre de l'utilisateur, relu par l'Explorateur.
void setRegistryWallpapers(const std::wstring &path)
{
    HKEY root = nullptr;
    const wchar_t *key = L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";
    if (RegOpenKeyExW(HKEY_CURRENT_USER, key, 0, KEY_READ, &root) != ERROR_SUCCESS)
        return;
    BYTE ids[16 * 64];
    DWORD size = sizeof(ids);
    if (RegQueryValueExW(root, L"VirtualDesktopIDs", nullptr, nullptr, ids, &size) == ERROR_SUCCESS) {
        for (DWORD i = 0; i + 16 <= size; i += 16) {
            GUID id;
            memcpy(&id, ids + i, 16);
            wchar_t guid[64];
            StringFromGUID2(id, guid, 64);
            const std::wstring sub = std::wstring(L"Desktops\\") + guid;
            HKEY desk = nullptr;
            if (RegOpenKeyExW(root, sub.c_str(), 0, KEY_SET_VALUE, &desk) == ERROR_SUCCESS) {
                RegSetValueExW(desk, L"Wallpaper", 0, REG_SZ, reinterpret_cast<const BYTE *>(path.c_str()),
                               DWORD((path.size() + 1) * sizeof(wchar_t)));
                RegCloseKey(desk);
            }
        }
    }
    RegCloseKey(root);
}

// Le bureau courant, sur tous les écrans, cadré comme le nôtre (couvrir, centré). Déjà posé partout : rien à faire
// (évite à l'Explorateur de tout repeindre).
void setCurrentDesktopWallpaper(const std::wstring &path)
{
    IDesktopWallpaper *dw = nullptr;
    if (FAILED(CoCreateInstance(__uuidof(DesktopWallpaper), nullptr, CLSCTX_ALL, IID_PPV_ARGS(&dw))))
        return;
    bool same = true;
    UINT count = 0;
    dw->GetMonitorDevicePathCount(&count);
    for (UINT i = 0; i < count && same; ++i) {
        LPWSTR monitor = nullptr, current = nullptr;
        if (SUCCEEDED(dw->GetMonitorDevicePathAt(i, &monitor)) && SUCCEEDED(dw->GetWallpaper(monitor, &current))
            && current)
            same = _wcsicmp(current, path.c_str()) == 0;
        CoTaskMemFree(current);
        CoTaskMemFree(monitor);
    }
    DESKTOP_WALLPAPER_POSITION position = DWPOS_FILL;
    dw->GetPosition(&position);
    if (!same || position != DWPOS_FILL) {
        dw->SetPosition(DWPOS_FILL);
        dw->SetWallpaper(nullptr, path.c_str());
    }
    dw->Release();
}

// L'écran de verrouillage prend le même fond (API documentée Windows.System.UserProfile.LockScreen).
bool setLockScreen(const std::wstring &path)
{
    try {
        using namespace winrt::Windows;
        const auto file = Storage::StorageFile::GetFileFromPathAsync(path).get();
        System::UserProfile::LockScreen::SetImageFileAsync(file).get();
        return true;
    } catch (const winrt::hresult_error &) {
        return false;
    }
}

bool isReadableImage(const QString &path)
{
    QImageReader reader(path);
    return reader.canRead();
}

} // namespace

WallpaperService::WallpaperService(Config *config, QObject *parent) : QObject(parent), m_config(config)
{
    m_current = QDir::toNativeSeparators(desktop::currentWallpaper());
    m_requested = m_current;
    refreshList();
    connect(m_config, &Config::changed, this, &WallpaperService::refreshList);
}

void WallpaperService::refreshList()
{
    const QStringList list =
        wallpaper::list(wallpaper::folder(m_config->value(QStringLiteral("paths.wallpaperDir")).toString()));
    if (list == m_list)
        return;
    m_list = list;
    emit wallpapersChanged();
}

bool WallpaperService::request(const QString &path)
{
    const QFileInfo info(path);
    if (!info.isFile() || !isReadableImage(info.absoluteFilePath()))
        return false;
    const QString native = QDir::toNativeSeparators(info.absoluteFilePath());
    if (native == m_requested)
        return true;
    m_requested = native;
    emit requestedChanged();
    return true;
}

bool WallpaperService::requestRandom()
{
    refreshList();
    QStringList choices = m_list;
    if (choices.size() > 1)
        choices.removeAll(m_requested);
    if (choices.isEmpty())
        return false;
    return request(choices.at(QRandomGenerator::global()->bounded(int(choices.size()))));
}

void WallpaperService::commit(const QString &path)
{
    const QString native = QDir::toNativeSeparators(path);
    if (native.compare(m_current, Qt::CaseInsensitive) == 0 && m_applying.isEmpty()) {
        QMetaObject::invokeMethod(this, [this, native] { emit applied(native); }, Qt::QueuedConnection);
        return;
    }
    if (native == m_applying)
        return; // un autre écran l'a déjà demandé : `applied` viendra pour tous
    if (!m_applying.isEmpty()) {
        // Une pose est en cours : une seule à la fois, sinon la plus ancienne pourrait finir après la plus récente
        // et Windows garderait le mauvais fond. Seule la dernière demande attend.
        m_pending = native;
        return;
    }
    m_applying = native;
    const std::wstring wide = native.toStdWString();
    QPointer<WallpaperService> self(this);
    // Fil à part : l'appel COM va jusqu'à l'Explorateur, qui décode et repeint son fond (invisible, sous le nôtre).
    std::thread([self, wide, native] {
        QElapsedTimer clock;
        clock.start();
        qint64 explorerMs = 0;
        bool lock = false, all = false;
        // Explorateur : appartement STA, comme validé en phase 0.
        if (SUCCEEDED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED))) {
            setCurrentDesktopWallpaper(wide);
            all = setWallpaperForAllDesktops(wide);
            setRegistryWallpapers(wide);
            CoUninitialize();
        }
        explorerMs = clock.elapsed();
        // Écran de verrouillage : WinRT, dont on attend le résultat, ce qui est interdit dans un STA.
        try {
            winrt::init_apartment(winrt::apartment_type::multi_threaded);
            lock = setLockScreen(wide);
            winrt::uninit_apartment();
        } catch (const winrt::hresult_error &) {
            lock = false;
        }
        const qint64 totalMs = clock.elapsed();
        QMetaObject::invokeMethod(QCoreApplication::instance(), [self, native, all, lock, explorerMs, totalMs] {
            qInfo().noquote() << QStringLiteral("Fond posé en %1 ms (Explorateur %2 ms, écran de verrouillage %3 ms) : %4")
                                     .arg(totalMs).arg(explorerMs).arg(totalMs - explorerMs).arg(native);
            if (!all)
                qInfo("Fond : interface « tous les bureaux » indisponible, seul le bureau courant l'a reçu.");
            if (!lock)
                qInfo("Fond : l'écran de verrouillage n'a pas pu le recevoir.");
            if (!self)
                return;
            self->m_applying.clear();
            self->m_current = native;
            emit self->currentChanged();
            emit self->applied(native);
            const QString next = std::exchange(self->m_pending, QString());
            if (!next.isEmpty() && next != native)
                self->commit(next);
        }, Qt::QueuedConnection);
    }).detach();
}

QString WallpaperService::thumbnail(const QString &path)
{
    const QFileInfo info(path);
    if (!info.isFile())
        return {};
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) // %LOCALAPPDATA%
                        + QStringLiteral("/Azuria/cache/thumbs");
    const QString file = wallpaper::thumbnailFile(dir, info.absoluteFilePath(), info.lastModified(), info.size());
    if (QFileInfo::exists(file))
        return QUrl::fromLocalFile(file).toString();
    if (m_thumbsPending.contains(file))
        return {};
    m_thumbsPending.insert(file);
    QPointer<WallpaperService> self(this);
    const QString source = info.absoluteFilePath();
    QThreadPool::globalInstance()->start([self, dir, file, source, path] {
        QDir().mkpath(dir);
        QImageReader reader(source);
        reader.setAutoTransform(true);
        if (reader.supportsOption(QImageIOHandler::ScaledSize) && reader.size().isValid())
            reader.setScaledSize(reader.size().scaled(320, 320, Qt::KeepAspectRatioByExpanding));
        QImage image = reader.read();
        if (!image.isNull() && (image.width() > 320 * 2 || image.height() > 320 * 2))
            image = image.scaled(320, 320, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
        const bool ok = !image.isNull() && image.save(file, "JPG", 85);
        QMetaObject::invokeMethod(QCoreApplication::instance(), [self, file, path, ok] {
            if (!self)
                return;
            self->m_thumbsPending.remove(file);
            if (ok)
                emit self->thumbnailReady(path, QUrl::fromLocalFile(file).toString());
        }, Qt::QueuedConnection);
    });
    return {};
}

} // namespace azuria
