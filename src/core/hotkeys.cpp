#include "hotkeys.h"

#include <QPointer>

#include <windows.h>

namespace azuria {

namespace {

QPointer<Hotkeys> g_hotkeys;

LRESULT CALLBACK keyboardProc(int code, WPARAM wp, LPARAM lp)
{
    if (code == HC_ACTION && g_hotkeys) {
        const auto *k = reinterpret_cast<const KBDLLHOOKSTRUCT *>(lp);
        const bool down = wp == WM_KEYDOWN || wp == WM_SYSKEYDOWN;
        if (g_hotkeys->onKey(k->vkCode, down, k->flags & LLKHF_INJECTED))
            return 1;
    }
    return CallNextHookEx(nullptr, code, wp, lp);
}

bool held(int vk)
{
    return GetAsyncKeyState(vk) < 0;
}

} // namespace

Hotkeys::Hotkeys(std::function<bool()> shouldCreateDesktop, QObject *parent)
    : QObject(parent), m_shouldCreateDesktop(std::move(shouldCreateDesktop))
{
    g_hotkeys = this;
    setEnabled(true);
}

Hotkeys::~Hotkeys()
{
    setEnabled(false);
}

void Hotkeys::setEnabled(bool enabled)
{
    if (enabled && !m_hook)
        m_hook = SetWindowsHookExW(WH_KEYBOARD_LL, keyboardProc, GetModuleHandleW(nullptr), 0);
    else if (!enabled && m_hook) {
        UnhookWindowsHookEx(static_cast<HHOOK>(m_hook));
        m_hook = nullptr;
    }
}

// Le crochet doit répondre vite (Windows le saute au-delà de ~300 ms) : rien de lent ici, l'action est différée.
bool Hotkeys::onKey(unsigned vk, bool down, bool injected)
{
    if (injected || !down || vk != VK_RIGHT)
        return false;
    if (!held(VK_CONTROL) || !(held(VK_LWIN) || held(VK_RWIN)) || held(VK_SHIFT) || held(VK_MENU))
        return false;
    if (!m_shouldCreateDesktop || !m_shouldCreateDesktop())
        return false;
    // Ctrl et Win sont déjà enfoncés par l'utilisateur : il suffit d'ajouter D (Ctrl+Win+D crée un bureau et y va).
    QMetaObject::invokeMethod(this, [] {
        INPUT keys[2]{};
        keys[0].type = keys[1].type = INPUT_KEYBOARD;
        keys[0].ki.wVk = keys[1].ki.wVk = 'D';
        keys[1].ki.dwFlags = KEYEVENTF_KEYUP;
        SendInput(2, keys, sizeof(INPUT));
    }, Qt::QueuedConnection);
    return true;
}

} // namespace azuria
