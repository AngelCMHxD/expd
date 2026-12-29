#include "LayerWindow.h"

#include <LayerShellQt/Window>
#include <QEvent>
#include <QGuiApplication>
#include <QPlatformSurfaceEvent>
#include <QResizeEvent>

LayerWindow::LayerWindow(QWindow *parent)
    : QQuickWindow(parent)
{
    setColor(Qt::transparent);
    setFlags(Qt::FramelessWindowHint);
    // Attach LayerShellQt integration BEFORE any platform surface or QML visible binding runs!
    LayerShellQt::Window::get(this);

    connect(this, &QWindow::heightChanged, this, [this]() {
        if (m_complete) {
            applyLayerShell();
            if (m_maskEnabled) applyMask();
        }
    });
    connect(this, &QWindow::widthChanged, this, [this]() {
        if (m_complete) {
            applyLayerShell();
            if (m_maskEnabled) applyMask();
        }
    });
}

void LayerWindow::componentComplete()
{
    m_complete = true;
    applyLayerShell();
    applyMask();
    if (m_layerVisible) {
        setVisible(true);
    }
}

void LayerWindow::setLayerVisible(bool v)
{
    if (m_layerVisible == v) return;
    m_layerVisible = v;
    if (m_complete) {
        if (v) {
            applyLayerShell();
            applyMask();
        }
        setVisible(v);
    }
    emit layerVisibleChanged();
}

bool LayerWindow::event(QEvent *ev)
{
    if (ev->type() == QEvent::PlatformSurface) {
        auto *surfaceEv = static_cast<QPlatformSurfaceEvent *>(ev);
        if (surfaceEv->surfaceEventType() == QPlatformSurfaceEvent::SurfaceCreated) {
            applyLayerShell();
            applyMask();
        }
    } else if (ev->type() == QEvent::Show) {
        applyLayerShell();
        applyMask();
    }
    return QQuickWindow::event(ev);
}

void LayerWindow::resizeEvent(QResizeEvent *ev)
{
    QQuickWindow::resizeEvent(ev);
    if (m_maskEnabled) {
        applyMask();
    }
}

void LayerWindow::applyLayerShell()
{
    auto *lsw = LayerShellQt::Window::get(this);
    if (!lsw) {
        return;
    }

    LayerShellQt::Window::Anchors anchors = {};
    if (m_anchorTop)
        anchors |= LayerShellQt::Window::AnchorTop;
    if (m_anchorBottom)
        anchors |= LayerShellQt::Window::AnchorBottom;
    if (m_anchorLeft)
        anchors |= LayerShellQt::Window::AnchorLeft;
    if (m_anchorRight)
        anchors |= LayerShellQt::Window::AnchorRight;
    lsw->setAnchors(anchors);

    lsw->setMargins(QMargins(m_marginLeft, m_marginTop, m_marginRight, m_marginBottom));
    lsw->setExclusiveZone(m_exclusiveZone);

    if (m_layer == QLatin1String("background")) {
        lsw->setLayer(LayerShellQt::Window::LayerBackground);
    } else if (m_layer == QLatin1String("bottom")) {
        lsw->setLayer(LayerShellQt::Window::LayerBottom);
    } else if (m_layer == QLatin1String("overlay")) {
        lsw->setLayer(LayerShellQt::Window::LayerOverlay);
    } else {
        lsw->setLayer(LayerShellQt::Window::LayerTop);
    }

    if (m_keyboardFocus == QLatin1String("exclusive")) {
        lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive);
    } else if (m_keyboardFocus == QLatin1String("ondemand")) {
        lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityOnDemand);
    } else {
        lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
    }

    if (!m_scope.isEmpty()) {
        lsw->setScope(m_scope);
    }

    if (!m_targetScreenName.isEmpty()) {
        for (QScreen *s : QGuiApplication::screens()) {
            if (s && s->name() == m_targetScreenName) {
                if (screen() != s) setScreen(s);
                [](auto *w, QScreen *scr) {
                    if constexpr (requires { w->setScreen(scr); }) {
                        w->setScreen(scr);
                    }
                }(lsw, s);
                break;
            }
        }
    }

    const int desiredW = (m_anchorLeft && m_anchorRight) ? 0 : qMax(1, width());
    const int desiredH = (m_anchorTop && m_anchorBottom) ? 0 : qMax(1, height());
    [](auto *w, const QSize &sz) {
        if constexpr (requires { w->setDesiredSize(sz); }) {
            w->setDesiredSize(sz);
        }
    }(lsw, QSize(desiredW, desiredH));
}

void LayerWindow::applyMask()
{
    auto setClickThrough = [this](bool transparent) {
        if (flags().testFlag(Qt::WindowTransparentForInput) != transparent) {
            setFlag(Qt::WindowTransparentForInput, transparent);
        }
    };

    if (!m_maskEnabled) {
        setClickThrough(false);
        setMask(QRegion());
        if (isVisible()) {
            requestUpdate();
        }
        return;
    }

    QRegion region;
    if (!m_maskRects.isEmpty()) {
        for (const QVariant &item : std::as_const(m_maskRects)) {
            QRect r;
            if (item.canConvert<QRect>()) {
                r = item.toRect();
            } else if (item.canConvert<QVariantMap>()) {
                const QVariantMap m = item.toMap();
                r = QRect(
                    m.value(QStringLiteral("x")).toInt(),
                    m.value(QStringLiteral("y")).toInt(),
                    m.value(QStringLiteral("width")).toInt(),
                    m.value(QStringLiteral("height")).toInt()
                );
            }
            if (r.isValid() && r.width() > 0 && r.height() > 0) {
                region |= r;
            }
        }
    } else if (m_maskRect.isValid() && m_maskRect.width() > 0 && m_maskRect.height() > 0) {
        region = QRegion(m_maskRect);
    }

    if (region.isEmpty()) {
        // Qt6 Wayland treats QWindow::setMask(QRegion()) / QRegion(0,0,0,0) as
        // "no mask" (full surface accepts input). WindowTransparentForInput sets
        // an empty wl_region so the surface is genuinely click-through.
        setClickThrough(true);
        setMask(QRegion());
    } else {
        setClickThrough(false);
        setMask(region);
    }
    if (isVisible()) {
        requestUpdate();
    }
}

void LayerWindow::setAnchorTop(bool v)
{
    if (m_anchorTop == v) return;
    m_anchorTop = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setAnchorBottom(bool v)
{
    if (m_anchorBottom == v) return;
    m_anchorBottom = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setAnchorLeft(bool v)
{
    if (m_anchorLeft == v) return;
    m_anchorLeft = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setAnchorRight(bool v)
{
    if (m_anchorRight == v) return;
    m_anchorRight = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setMarginTop(int v)
{
    if (m_marginTop == v) return;
    m_marginTop = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setMarginBottom(int v)
{
    if (m_marginBottom == v) return;
    m_marginBottom = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setMarginLeft(int v)
{
    if (m_marginLeft == v) return;
    m_marginLeft = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setMarginRight(int v)
{
    if (m_marginRight == v) return;
    m_marginRight = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setExclusiveZone(int v)
{
    if (m_exclusiveZone == v) return;
    m_exclusiveZone = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setLayer(const QString &v)
{
    if (m_layer == v) return;
    m_layer = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setKeyboardFocus(const QString &v)
{
    if (m_keyboardFocus == v) return;
    m_keyboardFocus = v;
    if (m_complete) {
        if (auto *lsw = LayerShellQt::Window::get(this)) {
            if (m_keyboardFocus == QLatin1String("exclusive")) {
                lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive);
            } else if (m_keyboardFocus == QLatin1String("ondemand")) {
                lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityOnDemand);
            } else {
                lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
            }
            if (isVisible()) {
                requestUpdate();
            }
        }
    }
    emit layoutPropsChanged();
}

void LayerWindow::setScope(const QString &v)
{
    if (m_scope == v) return;
    m_scope = v;
    if (m_complete) applyLayerShell();
    emit layoutPropsChanged();
}

void LayerWindow::setTargetScreen(QScreen *s)
{
    if (screen() == s) return;
    setScreen(s);
    if (m_complete) applyLayerShell();
    emit targetScreenChanged();
}

void LayerWindow::setTargetScreenName(const QString &name)
{
    if (m_targetScreenName == name) return;
    m_targetScreenName = name;
    if (!name.isEmpty()) {
        for (QScreen *s : QGuiApplication::screens()) {
            if (s && s->name() == name) {
                setTargetScreen(s);
                break;
            }
        }
    }
    emit targetScreenNameChanged();
}

void LayerWindow::setMaskEnabled(bool v)
{
    if (m_maskEnabled == v) return;
    m_maskEnabled = v;
    if (m_complete) applyMask();
    emit maskChanged();
}

void LayerWindow::setMaskRect(const QRect &v)
{
    if (m_maskRect == v) return;
    m_maskRect = v;
    if (m_complete && m_maskEnabled) applyMask();
    emit maskChanged();
}

void LayerWindow::setMaskRects(const QVariantList &v)
{
    if (m_maskRects == v) return;
    m_maskRects = v;
    if (m_complete && m_maskEnabled) applyMask();
    emit maskChanged();
}
