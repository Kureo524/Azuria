#include "scheme.h"

#include <map>
#include <memory>
#include <vector>

#include "cpp/cam/hct.h"
#include "cpp/dynamiccolor/dynamic_scheme.h"
#include "cpp/quantize/celebi.h"
#include "cpp/scheme/scheme_content.h"
#include "cpp/scheme/scheme_expressive.h"
#include "cpp/scheme/scheme_fidelity.h"
#include "cpp/scheme/scheme_fruit_salad.h"
#include "cpp/scheme/scheme_monochrome.h"
#include "cpp/scheme/scheme_neutral.h"
#include "cpp/scheme/scheme_rainbow.h"
#include "cpp/scheme/scheme_tonal_spot.h"
#include "cpp/scheme/scheme_vibrant.h"
#include "cpp/score/score.h"

namespace mcu = material_color_utilities;

namespace azuria::scheme {

namespace {

const QStringList kVariants = {
    QStringLiteral("tonalSpot"), QStringLiteral("vibrant"),    QStringLiteral("expressive"),
    QStringLiteral("fidelity"),  QStringLiteral("content"),    QStringLiteral("monochrome"),
    QStringLiteral("neutral"),   QStringLiteral("rainbow"),    QStringLiteral("fruitSalad"),
};

std::unique_ptr<mcu::DynamicScheme> make(QRgb source, const QString &variant, bool dark)
{
    const mcu::Hct hct(static_cast<mcu::Argb>(source | 0xFF000000u));
    if (variant == QLatin1StringView("vibrant"))    return std::make_unique<mcu::SchemeVibrant>(hct, dark);
    if (variant == QLatin1StringView("expressive")) return std::make_unique<mcu::SchemeExpressive>(hct, dark);
    if (variant == QLatin1StringView("fidelity"))   return std::make_unique<mcu::SchemeFidelity>(hct, dark);
    if (variant == QLatin1StringView("content"))    return std::make_unique<mcu::SchemeContent>(hct, dark);
    if (variant == QLatin1StringView("monochrome")) return std::make_unique<mcu::SchemeMonochrome>(hct, dark);
    if (variant == QLatin1StringView("neutral"))    return std::make_unique<mcu::SchemeNeutral>(hct, dark);
    if (variant == QLatin1StringView("rainbow"))    return std::make_unique<mcu::SchemeRainbow>(hct, dark);
    if (variant == QLatin1StringView("fruitSalad")) return std::make_unique<mcu::SchemeFruitSalad>(hct, dark);
    return std::make_unique<mcu::SchemeTonalSpot>(hct, dark);
}

using Getter = mcu::Argb (mcu::DynamicScheme::*)() const;
struct Role { const char *name; Getter get; };

// Les rôles exposés au QML (docs/da.md §3), dans l'ordre de la spécification M3.
const Role kRoles[] = {
    {"background", &mcu::DynamicScheme::GetBackground},
    {"onBackground", &mcu::DynamicScheme::GetOnBackground},
    {"surface", &mcu::DynamicScheme::GetSurface},
    {"surfaceDim", &mcu::DynamicScheme::GetSurfaceDim},
    {"surfaceBright", &mcu::DynamicScheme::GetSurfaceBright},
    {"surfaceContainerLowest", &mcu::DynamicScheme::GetSurfaceContainerLowest},
    {"surfaceContainerLow", &mcu::DynamicScheme::GetSurfaceContainerLow},
    {"surfaceContainer", &mcu::DynamicScheme::GetSurfaceContainer},
    {"surfaceContainerHigh", &mcu::DynamicScheme::GetSurfaceContainerHigh},
    {"surfaceContainerHighest", &mcu::DynamicScheme::GetSurfaceContainerHighest},
    {"onSurface", &mcu::DynamicScheme::GetOnSurface},
    {"surfaceVariant", &mcu::DynamicScheme::GetSurfaceVariant},
    {"onSurfaceVariant", &mcu::DynamicScheme::GetOnSurfaceVariant},
    {"inverseSurface", &mcu::DynamicScheme::GetInverseSurface},
    {"inverseOnSurface", &mcu::DynamicScheme::GetInverseOnSurface},
    {"outline", &mcu::DynamicScheme::GetOutline},
    {"outlineVariant", &mcu::DynamicScheme::GetOutlineVariant},
    {"shadow", &mcu::DynamicScheme::GetShadow},
    {"scrim", &mcu::DynamicScheme::GetScrim},
    {"surfaceTint", &mcu::DynamicScheme::GetSurfaceTint},
    {"primary", &mcu::DynamicScheme::GetPrimary},
    {"onPrimary", &mcu::DynamicScheme::GetOnPrimary},
    {"primaryContainer", &mcu::DynamicScheme::GetPrimaryContainer},
    {"onPrimaryContainer", &mcu::DynamicScheme::GetOnPrimaryContainer},
    {"inversePrimary", &mcu::DynamicScheme::GetInversePrimary},
    {"secondary", &mcu::DynamicScheme::GetSecondary},
    {"onSecondary", &mcu::DynamicScheme::GetOnSecondary},
    {"secondaryContainer", &mcu::DynamicScheme::GetSecondaryContainer},
    {"onSecondaryContainer", &mcu::DynamicScheme::GetOnSecondaryContainer},
    {"tertiary", &mcu::DynamicScheme::GetTertiary},
    {"onTertiary", &mcu::DynamicScheme::GetOnTertiary},
    {"tertiaryContainer", &mcu::DynamicScheme::GetTertiaryContainer},
    {"onTertiaryContainer", &mcu::DynamicScheme::GetOnTertiaryContainer},
    {"error", &mcu::DynamicScheme::GetError},
    {"onError", &mcu::DynamicScheme::GetOnError},
    {"errorContainer", &mcu::DynamicScheme::GetErrorContainer},
    {"onErrorContainer", &mcu::DynamicScheme::GetOnErrorContainer},
};

} // namespace

QStringList variants()
{
    return kVariants;
}

bool isVariant(const QString &name)
{
    return kVariants.contains(name);
}

QStringList roleNames()
{
    QStringList out;
    for (const Role &r : kRoles)
        out << QString::fromLatin1(r.name);
    return out;
}

QList<QPair<QString, QColor>> generate(QRgb source, const QString &variant, bool dark)
{
    const auto s = make(source, variant, dark);
    QList<QPair<QString, QColor>> out;
    out.reserve(int(std::size(kRoles)));
    for (const Role &r : kRoles)
        out.append({QString::fromLatin1(r.name), QColor::fromRgba(((*s).*r.get)())});
    return out;
}

QRgb sourceFromImage(const QImage &image)
{
    if (image.isNull())
        return 0xFF4285F4; // repli de la bibliothèque (bleu Google)
    // 128 px de large suffisent : la quantification ne garde que 128 couleurs.
    const QImage small = image.scaledToWidth(std::min(128, image.width()), Qt::FastTransformation)
                             .convertToFormat(QImage::Format_ARGB32);
    std::vector<mcu::Argb> pixels;
    pixels.reserve(size_t(small.width()) * size_t(small.height()));
    for (int y = 0; y < small.height(); ++y) {
        const auto *line = reinterpret_cast<const QRgb *>(small.constScanLine(y));
        for (int x = 0; x < small.width(); ++x)
            if (qAlpha(line[x]) == 255)
                pixels.push_back(line[x]);
    }
    if (pixels.empty())
        return 0xFF4285F4;
    const mcu::QuantizerResult quantized = mcu::QuantizeCelebi(pixels, 128);
    const std::vector<mcu::Argb> ranked = mcu::RankedSuggestions(quantized.color_to_count);
    return ranked.empty() ? 0xFF4285F4 : ranked.front();
}

double toneOf(QRgb color)
{
    return mcu::Hct(static_cast<mcu::Argb>(color | 0xFF000000u)).get_tone();
}

} // namespace azuria::scheme
