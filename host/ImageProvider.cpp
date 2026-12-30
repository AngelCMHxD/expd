#include "ImageProvider.h"
#include "VideoDecode.h"

#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QIcon>
#include <QImageReader>
#include <QMutex>
#include <QMutexLocker>
#include <QPainter>
#include <QPainterPath>
#include <QThread>
#include <QUrl>
#include <QtEndian>

#include <cmath>

ExpressiveImageProvider::ExpressiveImageProvider(ShellBridge *bridge)
    : QQuickImageProvider(QQuickImageProvider::Image)
    , m_bridge(bridge)
{
}

static QImage loadFileScaled(const QString &path, const QSize &requestedSize)
{
    if (path.isEmpty() || !QFileInfo::exists(path)) {
        return {};
    }
    if (isVideoWallpaperPath(path)) {
        return decodeVideoThumbnail(path, requestedSize);
    }
    QImageReader reader(path);
    reader.setAutoTransform(true);
    if (requestedSize.isValid() && requestedSize.width() > 0 && requestedSize.height() > 0) {
        const QSize orig = reader.size();
        if (orig.isValid() && orig.width() > 0 && orig.height() > 0) {
            QSize scaled = orig.scaled(requestedSize, Qt::KeepAspectRatioByExpanding);
            reader.setScaledSize(scaled);
        } else {
            reader.setScaledSize(requestedSize);
        }
    }
    return reader.read();
}

static QMutex g_iconCacheMutex;
static QHash<QString, QImage> g_iconCache;
static QString g_activeIconTheme;

void ExpressiveImageProvider::setActiveIconTheme(const QString &themeName)
{
    QMutexLocker lock(&g_iconCacheMutex);
    g_activeIconTheme = themeName;
    g_iconCache.clear();
}

void ExpressiveImageProvider::clearIconCache()
{
    QMutexLocker lock(&g_iconCacheMutex);
    g_iconCache.clear();
}

// QIcon / QPixmap are only safe on the GUI thread. Qt Quick calls requestImage() from its
// QQuickPixmapReader worker thread, so theme icons are rasterized on the GUI thread (blocking
// hop) and memoized to keep subsequent lookups lock-cheap.
static QImage themeIconOnGuiThread(const QString &name, int target)
{
    QString key;
    {
        QMutexLocker lock(&g_iconCacheMutex);
        key = g_activeIconTheme + QLatin1Char('|') + name + QLatin1Char('@') + QString::number(target);
        const auto it = g_iconCache.constFind(key);
        if (it != g_iconCache.constEnd()) {
            return it.value();
        }
    }

    QImage result;
    auto work = [&]() {
        const QIcon icon = QIcon::fromTheme(name);
        if (!icon.isNull()) {
            result = icon.pixmap(QSize(target, target)).toImage();
        }
    };
    QCoreApplication *app = QCoreApplication::instance();
    if (!app) {
        return {};
    }
    if (QThread::currentThread() == app->thread()) {
        work();
    } else {
        QMetaObject::invokeMethod(app, work, Qt::BlockingQueuedConnection);
    }

    // Only memoize found icons so newly installed app/theme icons appear without restarting expd.
    if (!result.isNull()) {
        QMutexLocker lock(&g_iconCacheMutex);
        g_iconCache.insert(key, result);
    }
    return result;
}

static QImage loadThemeOrFileIcon(const QString &iconSpec, const QSize &requestedSize)
{
    if (iconSpec.isEmpty()) {
        return {};
    }
    const int target = (requestedSize.isValid() && requestedSize.width() > 0)
        ? qMax(requestedSize.width(), requestedSize.height())
        : 48;

    if (iconSpec.startsWith(QLatin1Char('/')) && QFileInfo::exists(iconSpec)) {
        return loadFileScaled(iconSpec, QSize(target, target));
    }
    return themeIconOnGuiThread(iconSpec, target);
}

static QImage loadXcursorImage(const QString &filePath, int preferredSize)
{
    QFile f(filePath);
    if (!f.open(QIODevice::ReadOnly)) {
        return {};
    }
    const QByteArray hdr = f.read(16);
    if (hdr.size() < 16 || std::memcmp(hdr.constData(), "Xcur", 4) != 0) {
        return {};
    }
    const quint32 headerSize = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(hdr.constData() + 4));
    const quint32 ntoc = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(hdr.constData() + 12));
    if (ntoc == 0 || ntoc > 4096 || !f.seek(headerSize)) {
        return {};
    }

    quint32 bestPos = 0;
    int bestDiff = INT_MAX;
    for (quint32 i = 0; i < ntoc; ++i) {
        const QByteArray toc = f.read(12);
        if (toc.size() < 12) break;
        const quint32 type = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(toc.constData()));
        const quint32 subtype = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(toc.constData() + 4));
        const quint32 pos = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(toc.constData() + 8));
        if (type == 0xfffd0002U) {
            const int diff = std::abs(static_cast<int>(subtype) - preferredSize);
            if (diff < bestDiff) {
                bestDiff = diff;
                bestPos = pos;
            }
        }
    }
    if (bestPos == 0 || !f.seek(bestPos)) {
        return {};
    }
    const QByteArray ch = f.read(36);
    if (ch.size() < 36) return {};
    const quint32 width = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(ch.constData() + 16));
    const quint32 height = qFromLittleEndian<quint32>(reinterpret_cast<const uchar *>(ch.constData() + 20));
    if (width == 0 || height == 0 || width > 512 || height > 512) {
        return {};
    }
    const qint64 byteCount = static_cast<qint64>(width) * static_cast<qint64>(height) * 4;
    const QByteArray pixels = f.read(byteCount);
    if (pixels.size() < byteCount) return {};

    QImage img(static_cast<int>(width), static_cast<int>(height), QImage::Format_ARGB32_Premultiplied);
    for (quint32 y = 0; y < height; ++y) {
        QRgb *dst = reinterpret_cast<QRgb *>(img.scanLine(static_cast<int>(y)));
        const uchar *src = reinterpret_cast<const uchar *>(pixels.constData()) + static_cast<qint64>(y) * width * 4;
        for (quint32 x = 0; x < width; ++x) {
            dst[x] = qFromLittleEndian<quint32>(src + x * 4);
        }
    }
    return img;
}

static QImage loadInstalledCursorPreview(const QString &themeId, int targetSize)
{
    if (themeId.isEmpty() || themeId.contains(QLatin1Char('/')) || themeId.contains(QLatin1String(".."))) {
        return {};
    }
    const QString home = QDir::homePath();
    const QStringList dirs = {
        home + QStringLiteral("/.icons"),
        home + QStringLiteral("/.local/share/icons"),
        QStringLiteral("/usr/local/share/icons"),
        QStringLiteral("/usr/share/icons"),
    };
    const QStringList names = {
        QStringLiteral("left_ptr"),
        QStringLiteral("default"),
        QStringLiteral("arrow"),
        QStringLiteral("top_left_arrow"),
    };
    for (const QString &base : dirs) {
        for (const QString &n : names) {
            const QString p = base + QLatin1Char('/') + themeId + QStringLiteral("/cursors/") + n;
            if (QFileInfo::exists(p)) {
                QImage img = loadXcursorImage(p, targetSize);
                if (!img.isNull()) {
                    return img.scaled(QSize(targetSize, targetSize), Qt::KeepAspectRatio, Qt::SmoothTransformation);
                }
            }
        }
    }
    return {};
}

static QImage renderCatalogCursorPreview(const QString &themeId, int targetSize)
{
    const int sz = qMax(24, targetSize);
    QImage img(sz, sz, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);

    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing, true);
    p.scale(sz / 32.0, sz / 32.0);

    QColor fill(QStringLiteral("#181A20"));
    QColor stroke(QStringLiteral("#FFFFFF"));
    qreal strokeW = 1.8;

    if (themeId == QLatin1String("Bibata-Modern-Ice")) {
        fill = QColor(QStringLiteral("#FFFFFF"));
        stroke = QColor(QStringLiteral("#181A20"));
    } else if (themeId == QLatin1String("phinger-cursors-light")) {
        fill = QColor(QStringLiteral("#F5F7FA"));
        stroke = QColor(QStringLiteral("#1E222A"));
        strokeW = 1.5;
    } else if (themeId == QLatin1String("phinger-cursors-dark")) {
        fill = QColor(QStringLiteral("#16181D"));
        stroke = QColor(QStringLiteral("#E5E9F0"));
        strokeW = 1.5;
    } else if (themeId == QLatin1String("catppuccin-mocha-dark-cursors")) {
        fill = QColor(QStringLiteral("#1E1E2E"));
        stroke = QColor(QStringLiteral("#B4BEFE"));
        strokeW = 1.7;
    }

    QPainterPath path;
    if (themeId.startsWith(QLatin1String("Bibata-"))) {
        path.moveTo(7.5, 4.5);
        path.lineTo(22.5, 17.5);
        path.quadTo(23.5, 18.6, 22.0, 19.1);
        path.lineTo(15.6, 20.1);
        path.lineTo(18.6, 26.2);
        path.quadTo(19.0, 27.3, 17.8, 27.8);
        path.lineTo(16.0, 28.5);
        path.quadTo(14.9, 28.9, 14.3, 27.7);
        path.lineTo(11.3, 21.4);
        path.lineTo(7.2, 25.4);
        path.quadTo(6.0, 26.3, 6.0, 24.7);
        path.lineTo(6.0, 5.5);
        path.quadTo(6.0, 3.8, 7.5, 4.5);
        path.closeSubpath();
    } else {
        path.moveTo(7.0, 4.0);
        path.lineTo(23.0, 18.2);
        path.lineTo(15.4, 19.2);
        path.lineTo(18.8, 26.5);
        path.lineTo(15.8, 27.9);
        path.lineTo(12.4, 20.6);
        path.lineTo(7.0, 25.2);
        path.closeSubpath();
    }

    p.setPen(QPen(stroke, strokeW, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(fill);
    p.drawPath(path);
    return img;
}

QImage ExpressiveImageProvider::requestImage(
    const QString &id,
    QSize *size,
    const QSize &requestedSize
)
{
    QImage img;
    const QString fullDecoded = QUrl::fromPercentEncoding(id.toUtf8());
    const bool isFileUri = fullDecoded.startsWith(QLatin1String("file/"));
    const qsizetype qIdx = isFileUri ? -1 : id.indexOf(QLatin1Char('?'));
    const QString rawId = (qIdx >= 0) ? id.left(qIdx) : id;
    const QString decoded = (qIdx >= 0) ? QUrl::fromPercentEncoding(rawId.toUtf8()) : fullDecoded;

    if (decoded.startsWith(QLatin1String("tray/")) || decoded.startsWith(QLatin1String("notif/"))) {
        if (m_bridge && m_bridge->rawCore()) {
            EsImageOut out{};
            const QByteArray keyBytes = decoded.toUtf8();
            if (es_core_get_image(m_bridge->rawCore(), keyBytes.constData(), &out) == 0
                && out.rgba_ptr && out.width > 0 && out.height > 0)
            {
                QImage view(
                    out.rgba_ptr,
                    out.width,
                    out.height,
                    out.width * 4,
                    QImage::Format_RGBA8888
                );
                img = view.copy();
                es_free_bytes(out.rgba_ptr, out.rgba_len);
            }
        }
    } else if (decoded.startsWith(QLatin1String("app/"))) {
        const QString appId = decoded.mid(4);
        if (m_bridge) {
            const QString spec = m_bridge->resolveIcon(appId);
            if (!spec.isEmpty()) {
                img = loadThemeOrFileIcon(spec, requestedSize);
            }
            if (img.isNull()) {
                img = loadThemeOrFileIcon(appId, requestedSize);
            }
            if (img.isNull()) {
                img = loadThemeOrFileIcon(appId.toLower(), requestedSize);
            }
            if (img.isNull() && appId.compare(QLatin1String("expd"), Qt::CaseInsensitive) == 0) {
                img = loadThemeOrFileIcon(QStringLiteral("preferences-system"), requestedSize);
                if (img.isNull()) {
                    img = loadThemeOrFileIcon(QStringLiteral("applications-system"), requestedSize);
                }
            }
        }
    } else if (decoded.startsWith(QLatin1String("icon/"))) {
        img = loadThemeOrFileIcon(decoded.mid(5), requestedSize);
    } else if (decoded.startsWith(QLatin1String("file/"))) {
        img = loadFileScaled(decoded.mid(5), requestedSize);
    } else if (decoded.startsWith(QLatin1String("cursor/"))) {
        const QString themeId = decoded.mid(7);
        const int target = (requestedSize.isValid() && requestedSize.width() > 0)
            ? qMax(requestedSize.width(), requestedSize.height())
            : 44;
        img = loadInstalledCursorPreview(themeId, target);
        if (img.isNull()) {
            img = renderCatalogCursorPreview(themeId, target);
        }
    }

    // Return a 1x1 transparent sentinel instead of a null QImage so Qt Quick doesn't spam
    // "Failed to get image from provider" warnings for apps without installed icons.
    if (img.isNull()) {
        img = QImage(1, 1, QImage::Format_RGBA8888);
        img.fill(Qt::transparent);
    }

    if (size) {
        *size = img.size();
    }
    return img;
}
