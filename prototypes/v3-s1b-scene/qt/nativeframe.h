#pragma once

#include <windows.h>
#include <vector>

struct MonitorInfo {
    HMONITOR handle;
    RECT rect;     // pixels physiques
    float scale;   // DPI effectif / 96
    UINT refreshHz;
};

std::vector<MonitorInfo> enumMonitors();

// Cadre de chaque écran, dessiné par DirectComposition + Direct2D dans une fenêtre sans tampon (même technique que le
// spike S1-a). Une fenêtre Qt plein écran coûterait deux tampons de la taille de l'écran : c'est la leçon de la V2.
class NativeFrames
{
public:
    NativeFrames(float thickness, float innerRadius, unsigned rgb);
    ~NativeFrames();
    const std::vector<MonitorInfo> &monitors() const { return m_monitors; }

private:
    struct Impl;
    Impl *d;
    std::vector<MonitorInfo> m_monitors;
};
