#include "ImageProvider.h"

#include <QFileInfo>
#include <QIcon>
#include <QImageReader>
#include <QUrl>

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
    QIcon icon = QIcon::fromTheme(iconSpec);
    if (!icon.isNull()) {
        return icon.pixmap(QSize(target, target)).toImage();
    }
    return {};
}

QImage ExpressiveImageProvider::requestImage(
    const QString &id,
    QSize *size,
    const QSize &requestedSize
)
{
    QImage img;
    const QString decoded = QUrl::fromPercentEncoding(id.toUtf8());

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
        }
    } else if (decoded.startsWith(QLatin1String("icon/"))) {
        img = loadThemeOrFileIcon(decoded.mid(5), requestedSize);
    } else if (decoded.startsWith(QLatin1String("file/"))) {
        img = loadFileScaled(decoded.mid(5), requestedSize);
    }

    if (size) {
        *size = img.size();
    }
    return img;
}
