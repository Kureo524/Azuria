#include "desktops.h"
#include "appwindow.h"

#include <QTimer>
#include <QUuid>
#include <QWinEventNotifier>

#include <windows.h>
#include <objbase.h>

#include <vector>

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
    if (m_helper)
        DestroyWindow(static_cast<HWND>(m_helper));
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
    QList<QByteArray> ids;
    if (m_key) {
        HKEY key = static_cast<HKEY>(m_key);
        ids = desktops::splitIds(readBinary(key, L"VirtualDesktopIDs"));
        current = qMax(0, desktops::indexOf(ids, readBinary(key, L"CurrentVirtualDesktop")));
        for (int i = 0; i < ids.size(); ++i) {
            const QString name = desktopName(key, ids.at(i));
            names << (name.isEmpty() ? QStringLiteral("Bureau %1").arg(i + 1) : name);
        }
    }
    if (names.isEmpty())
        names << QStringLiteral("Bureau 1"); // un seul bureau : Windows n'écrit pas toujours la liste
    if (names == m_names && current == m_current && ids == m_ids)
        return;
    m_names = names;
    m_current = current;
    m_ids = ids;
    emit changed();
    // Saut réussi : la fenêtre d'aide n'a plus de raison d'être.
    if (m_helperActivated && m_current == m_helperTarget)
        releaseHelper();
}

namespace {

const wchar_t *kHelperClass = L"AzuriaDesktopJump";
constexpr int kHelperTick = 5;        // ms entre deux essais de déplacement
constexpr int kHelperMaxTries = 60;   // ~300 ms pour que Windows crée la vue de la fenêtre, puis repli clavier
constexpr int kHelperTimeout = 1500;  // ms : le bureau n'a pas changé, on range la fenêtre d'aide

INPUT key(WORD vk, bool up)
{
    INPUT in{};
    in.type = INPUT_KEYBOARD;
    in.ki.wVk = vk;
    const bool extended = vk == VK_LWIN || vk == VK_LEFT || vk == VK_RIGHT;
    in.ki.dwFlags = (up ? KEYEVENTF_KEYUP : 0) | (extended ? KEYEVENTF_EXTENDEDKEY : 0);
    return in;
}

GUID guidOf(const QByteArray &id)
{
    GUID g{};
    memcpy(&g, id.constData(), 16);
    return g;
}

} // namespace

void DesktopsService::switchTo(int index)
{
    index = qMax(0, index);
    // Bureaux à créer, ou liste des bureaux illisible : le raccourci de Windows.
    if (index >= count() || m_ids.size() != count()) {
        sendKeys(index);
        return;
    }
    if (index == m_current)
        return;
    if (activateWindowOn(m_ids.at(index)))
        return;
    jumpWithHelper(index);
}

// Active la fenêtre d'appli la plus haute (hors fenêtres réduites) du bureau `id` : Windows y emmène directement.
bool DesktopsService::activateWindowOn(const QByteArray &id)
{
    if (!desktopManager() || id.size() != 16)
        return false;
    struct Find
    {
        GUID target;
        HWND found = nullptr;
    } find{guidOf(id)};
    EnumWindows([](HWND h, LPARAM p) -> BOOL {
        auto *f = reinterpret_cast<Find *>(p);
        if (IsIconic(h) || !isAppWindow(h, true))
            return TRUE;
        GUID g{};
        if (FAILED(desktopManager()->GetWindowDesktopId(h, &g)) || !IsEqualGUID(g, f->target))
            return TRUE;
        f->found = h;
        return FALSE;
    }, reinterpret_cast<LPARAM>(&find));
    return find.found && SetForegroundWindow(find.found);
}

// Bureau vide : une fenêtre à nous, invisible, y est déplacée puis activée.
void DesktopsService::jumpWithHelper(int index)
{
    if (!desktopManager()) {
        sendKeys(index);
        return;
    }
    if (!m_helper) {
        WNDCLASSW wc{};
        wc.lpfnWndProc = DefWindowProcW;
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpszClassName = kHelperClass;
        RegisterClassW(&wc);
        // Pas WS_EX_TOOLWINDOW ni WS_EX_NOACTIVATE : Windows ne range pas ces fenêtres sur un bureau.
        HWND h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT, kHelperClass, L"", WS_POPUP, 0, 0, 1, 1, nullptr,
                                 nullptr, wc.hInstance, nullptr);
        if (!h) {
            sendKeys(index);
            return;
        }
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        m_helper = h;
        m_helperTimer = new QTimer(this);
        m_helperTimer->setSingleShot(true);
        connect(m_helperTimer, &QTimer::timeout, this, &DesktopsService::helperTick);
    }
    HWND h = static_cast<HWND>(m_helper);
    m_helperTarget = index;
    m_helperTries = 0;
    m_helperActivated = false;
    // Pas de ITaskbarList::DeleteTab : il retire aussi la fenêtre de la vue des bureaux, et le saut n'a plus lieu.
    if (!IsWindowVisible(h))
        ShowWindow(h, SW_SHOWNOACTIVATE);
    // Jamais dans la foulée de l'affichage : tant que Windows n'a pas créé la vue de la fenêtre, le déplacement
    // répond « réussi » sans rien faire.
    m_helperTimer->start(kHelperTick);
}

void DesktopsService::helperTick()
{
    HWND h = static_cast<HWND>(m_helper);
    if (m_helperActivated || m_helperTarget < 0 || m_helperTarget >= m_ids.size()) {
        releaseHelper(); // délai dépassé, ou bureau disparu entre-temps
        return;
    }
    // La vue de bureau d'une fenêtre qu'on vient d'afficher arrive ~16 ms plus tard : on réessaie jusqu'à ce que
    // Windows la range bien sur le bureau cible (relu, pas seulement le code de retour).
    const GUID target = guidOf(m_ids.at(m_helperTarget));
    GUID now{};
    const HRESULT moved = desktopManager()->MoveWindowToDesktop(h, target);
    const bool arrived = SUCCEEDED(moved) && SUCCEEDED(desktopManager()->GetWindowDesktopId(h, &now))
                         && IsEqualGUID(now, target);
    if (arrived) {
        if (SetForegroundWindow(h)) {
            m_helperActivated = true;
            m_helperTimer->start(kHelperTimeout);
        } else {
            const int target = m_helperTarget;
            releaseHelper();
            sendKeys(target);
        }
        return;
    }
    if (++m_helperTries > kHelperMaxTries) {
        const int target = m_helperTarget;
        releaseHelper();
        sendKeys(target);
        return;
    }
    m_helperTimer->start(kHelperTick);
}

// Range la fenêtre d'aide. Si elle a le focus, on le rend au bureau (présent sur tous les bureaux virtuels) : sinon
// Windows pourrait activer une fenêtre d'un autre bureau, et y retourner.
void DesktopsService::releaseHelper()
{
    m_helperTarget = -1;
    m_helperActivated = false;
    if (m_helperTimer)
        m_helperTimer->stop();
    HWND h = static_cast<HWND>(m_helper);
    if (!h || !IsWindowVisible(h))
        return;
    if (GetForegroundWindow() == h)
        SetForegroundWindow(GetShellWindow());
    ShowWindow(h, SW_HIDE);
}

void DesktopsService::sendKeys(int index)
{
    index = qMax(0, index);
    std::vector<INPUT> keys{key(VK_LCONTROL, false), key(VK_LWIN, false)};
    const int count = this->count();
    const int target = qMin(index, count - 1);
    const int steps = target - m_current;
    for (int i = 0; i < qAbs(steps); ++i) {
        keys.push_back(key(steps > 0 ? VK_RIGHT : VK_LEFT, false));
        keys.push_back(key(steps > 0 ? VK_RIGHT : VK_LEFT, true));
    }
    // Bureaux qui manquent : Ctrl+Win+D en crée un à la fin et y va.
    for (int i = count; i <= index; ++i) {
        keys.push_back(key('D', false));
        keys.push_back(key('D', true));
    }
    keys.push_back(key(VK_LWIN, true));
    keys.push_back(key(VK_LCONTROL, true));
    if (keys.size() > 4)
        SendInput(UINT(keys.size()), keys.data(), sizeof(INPUT));
}

} // namespace azuria
