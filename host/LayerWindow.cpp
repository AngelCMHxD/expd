#include "LayerWindow.h"
#include "ShellBridge.h"

#include <LayerShellQt/Window>
#include <QEnterEvent>
#include <QEvent>
#include <QGuiApplication>
#include <QMouseEvent>
#include <QPlatformSurfaceEvent>
#include <QPointer>
#include <QResizeEvent>

#include <algorithm>
#include <cmath>

namespace {
QPointer<ShellBridge> s_pointerBridge;
}

void LayerWindow::setPointerBridge(ShellBridge *bridge)
{
    s_pointerBridge = bridge;
}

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

LayerWindow::~LayerWindow()
{
    if (s_pointerBridge) {
        s_pointerBridge->noteLayerDestroyed(this);
    }
}

QScreen *LayerWindow::resolvedScreen() const
{
    if (!m_targetScreenName.isEmpty()) {
        for (QScreen *s : QGuiApplication::screens()) {
            if (s && s->name() == m_targetScreenName) {
                return s;
            }
        }
    }
    return screen();
}

QString LayerWindow::resolvedScreenName() const
{
    if (!m_targetScreenName.isEmpty()) {
        return m_targetScreenName;
    }
    if (QScreen *s = screen()) {
        return s->name();
    }
    return {};
}

QString LayerWindow::adjacentScreenForExit() const
{
    if (!m_hasLastPointerPos || !m_lastMoveTimer.isValid() || m_lastMoveTimer.elapsed() >= 200) {
        return {};
    }
    const auto screens = QGuiApplication::screens();
    if (screens.size() <= 1) {
        return {};
    }
    QScreen *cur = resolvedScreen();
    if (!cur) {
        return {};
    }
    const QRect curGeo = cur->geometry();
    const double w = static_cast<double>(width());
    const double h = static_cast<double>(height());
    if (w <= 0.0 || h <= 0.0 || !curGeo.isValid()) {
        return {};
    }

    const double lx = m_lastPointerPos.x();
    const double ly = m_lastPointerPos.y();
    const double dx = m_lastPointerDelta.x();
    const double dy = m_lastPointerDelta.y();

    const bool touchesLeft = m_anchorLeft && m_marginLeft == 0
        && (m_exclusiveZone != 0 || w >= curGeo.width() - 1);
    const bool touchesRight = m_anchorRight && m_marginRight == 0
        && (m_exclusiveZone != 0 || w >= curGeo.width() - 1);
    const bool touchesTop = m_anchorTop && m_marginTop == 0
        && (m_exclusiveZone != 0 || h >= curGeo.height() - 1);
    const bool touchesBottom = m_anchorBottom && m_marginBottom == 0
        && (m_exclusiveZone != 0 || h >= curGeo.height() - 1);

    double screenLocalX = lx;
    if (!touchesLeft) {
        screenLocalX = touchesRight
            ? (curGeo.width() - w + lx)
            : ((curGeo.width() - w) * 0.5 + lx);
    }
    double screenLocalY = ly;
    if (!touchesTop) {
        screenLocalY = touchesBottom
            ? (curGeo.height() - h + ly)
            : ((curGeo.height() - h) * 0.5 + ly);
    }
    const int sx = std::clamp(static_cast<int>(std::lround(screenLocalX)), 0, std::max(0, curGeo.width() - 1));
    const int sy = std::clamp(static_cast<int>(std::lround(screenLocalY)), 0, std::max(0, curGeo.height() - 1));

    auto findAt = [&](const QPoint &pt) -> QString {
        for (QScreen *other : screens) {
            if (other && other != cur && other->geometry().contains(pt)) {
                return other->name();
            }
        }
        return {};
    };

    if (touchesLeft && dx < -0.5 && lx <= 120.0 && (lx + dx * 2.5) <= 2.0) {
        const QString hit = findAt(QPoint(curGeo.x() - 2, curGeo.y() + sy));
        if (!hit.isEmpty()) return hit;
    }
    if (touchesRight && dx > 0.5 && lx >= (w - 120.0) && (lx + dx * 2.5) >= (w - 2.0)) {
        const QString hit = findAt(QPoint(curGeo.x() + curGeo.width() + 2, curGeo.y() + sy));
        if (!hit.isEmpty()) return hit;
    }
    if (touchesTop && dy < -0.5 && ly <= 120.0 && (ly + dy * 2.5) <= 2.0) {
        const QString hit = findAt(QPoint(curGeo.x() + sx, curGeo.y() - 2));
        if (!hit.isEmpty()) return hit;
    }
    if (touchesBottom && dy > 0.5 && ly >= (h - 120.0) && (ly + dy * 2.5) >= (h - 2.0)) {
        const QString hit = findAt(QPoint(curGeo.x() + sx, curGeo.y() + curGeo.height() + 2));
        if (!hit.isEmpty()) return hit;
    }
    return {};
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
    switch (ev->type()) {
    case QEvent::PlatformSurface: {
        auto *surfaceEv = static_cast<QPlatformSurfaceEvent *>(ev);
        if (surfaceEv->surfaceEventType() == QPlatformSurfaceEvent::SurfaceCreated) {
            applyLayerShell();
            applyMask();
        }
        break;
    }
    case QEvent::Show:
        applyLayerShell();
        applyMask();
        break;
    case QEvent::Enter:
        if (auto *enterEv = static_cast<QEnterEvent *>(ev)) {
            m_lastPointerPos = enterEv->position();
            m_hasLastPointerPos = true;
            m_lastPointerDelta = QPointF(0.0, 0.0);
            m_lastMoveTimer.invalidate();
            if (s_pointerBridge) {
                s_pointerBridge->noteLayerPointerEnter(this, resolvedScreenName());
            }
        }
        break;
    case QEvent::MouseMove:
        if (auto *mouseEv = static_cast<QMouseEvent *>(ev)) {
            const QPointF pos = mouseEv->position();
            double movedPx = 0.0;
            if (m_hasLastPointerPos) {
                const QPointF delta = pos - m_lastPointerPos;
                if (!delta.isNull()) {
                    m_lastPointerDelta = delta;
                    m_lastMoveTimer.restart();
                    movedPx = std::hypot(delta.x(), delta.y());
                }
            }
            m_lastPointerPos = pos;
            m_hasLastPointerPos = true;
            if (s_pointerBridge) {
                s_pointerBridge->noteLayerPointerMotion(this, resolvedScreenName(), movedPx);
            }
        }
        break;
    case QEvent::MouseButtonPress:
        if (auto *mouseEv = static_cast<QMouseEvent *>(ev)) {
            m_lastPointerPos = mouseEv->position();
            m_hasLastPointerPos = true;
        }
        if (s_pointerBridge) {
            s_pointerBridge->noteLayerPointerClick(this, resolvedScreenName());
        }
        break;
    case QEvent::Wheel:
    case QEvent::TouchBegin:
        if (s_pointerBridge) {
            s_pointerBridge->noteLayerPointerClick(this, resolvedScreenName());
        }
        break;
    case QEvent::Leave: {
        const QString predicted = isVisible() ? adjacentScreenForExit() : QString();
        m_hasLastPointerPos = false;
        m_lastPointerDelta = QPointF(0.0, 0.0);
        m_lastMoveTimer.invalidate();
        if (s_pointerBridge) {
            s_pointerBridge->noteLayerPointerLeave(this, predicted);
        }
        break;
    }
    case QEvent::Hide:
        m_hasLastPointerPos = false;
        m_lastPointerDelta = QPointF(0.0, 0.0);
        m_lastMoveTimer.invalidate();
        if (s_pointerBridge) {
            s_pointerBridge->noteLayerPointerLeave(this, QString());
        }
        break;
    default:
        break;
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
