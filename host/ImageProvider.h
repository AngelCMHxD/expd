#pragma once

#include "ShellBridge.h"

#include <QQuickImageProvider>

class ExpressiveImageProvider : public QQuickImageProvider
{
public:
    explicit ExpressiveImageProvider(ShellBridge *bridge);

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override;
    static void setActiveIconTheme(const QString &themeName);
    static void clearIconCache();

private:
    ShellBridge *m_bridge = nullptr;
};
