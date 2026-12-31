#include "LayerWindow.h"
#include "ShellBridge.h"

#include <LayerShellQt/Window>
#include <QEnterEvent>
#include <QEvent>
#include <QGuiApplication>
#include <QMetaObject>
#include <QMouseEvent>
#include <QPlatformSurfaceEvent>
#include <QPointer>
#include <QResizeEvent>

#include <algorithm>
#include <cmath>
#include <cstring>

#ifdef EXPD_HAVE_POINTER_CONSTRAINTS
#include <qpa/qplatformwindow_p.h>
#include <wayland-client.h>
#include "pointer-constraints-unstable-v1-client-protocol.h"
#endif

namespace {
QPointer<ShellBridge> s_pointerBridge;

#ifdef EXPD_HAVE_POINTER_CONSTRAINTS
struct PointerConstraintsState {
    wl_display *display = nullptr;
    zwp_pointer_constraints_v1 *constraints = nullptr;
    bool probed = false;
};

PointerConstraintsState s_pcState;

void onRegistryGlobal(
    void *data,
    wl_registry *registry,
    uint32_t name,
    const char *interface,
    uint32_t version
)
{
    auto *st = static_cast<PointerConstraintsState *>(data);
    if (std::strcmp(interface, zwp_pointer_constraints_v1_interface.name) == 0 && !st->constraints) {
        st->constraints = static_cast<zwp_pointer_constraints_v1 *>(
            wl_registry_bind(registry, name, &zwp_pointer_constraints_v1_interface, std::min(version, 1u))
        );
    }
}

void onRegistryGlobalRemove(void *, wl_registry *, uint32_t) {}

const wl_registry_listener s_registryListener = {
    onRegistryGlobal,
    onRegistryGlobalRemove,
};

PointerConstraintsState *ensurePointerConstraints()
{
    auto *wlApp = qApp ? qApp->nativeInterface<QNativeInterface::QWaylandApplication>() : nullptr;
    if (!wlApp) return nullptr;
    wl_display *disp = wlApp->display();
    if (!disp) return nullptr;
    if (s_pcState.probed && s_pcState.display == disp) {
        return s_pcState.constraints ? &s_pcState : nullptr;
    }
    s_pcState.display = disp;
    s_pcState.probed = true;
    s_pcState.constraints = nullptr;
    wl_registry *reg = wl_display_get_registry(disp);
    if (reg) {
        wl_registry_add_listener(reg, &s_registryListener, &s_pcState);
        wl_display_roundtrip(disp);
        wl_registry_destroy(reg);
    }
    return s_pcState.constraints ? &s_pcState : nullptr;
}

void onPointerConfined(void *, zwp_confined_pointer_v1 *) {}

void onPointerUnconfined(void *data, zwp_confined_pointer_v1 *confined)
{
    if (confined) {
        zwp_confined_pointer_v1_destroy(confined);
    }
    auto **slot = static_cast<void **>(data);
    if (slot) *slot = nullptr;
}

const zwp_confined_pointer_v1_listener s_confinedListener = {
    onPointerConfined,
    onPointerUnconfined,
};
#endif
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
    setProperty("_expdSceneGraphGuarded", true);
    // Attach LayerShellQt integration BEFORE any platform surface or QML visible binding runs!
    LayerShellQt::Window::get(this);

    connect(this, &QQuickWindow::sceneGraphError, this, &LayerWindow::handleSceneGraphError);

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
    releaseStickyConfinement();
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
    if (m_layerVisible && !m_graphicsFailed) {
        setVisible(true);
    }
}

void LayerWindow::setLayerVisible(bool v)
{
    if (v && m_graphicsFailed) return;
    if (m_layerVisible == v) return;
    m_layerVisible = v;
    if (!v) {
        releaseStickyConfinement();
    }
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
            m_pointerInside = true;
            m_lastPointerPos = enterEv->position();
            m_hasLastPointerPos = true;
            m_lastPointerDelta = QPointF(0.0, 0.0);
            m_lastMoveTimer.invalidate();
            updateStickyCornerConfinement(m_lastPointerPos);
            if (s_pointerBridge) {
                s_pointerBridge->noteLayerPointerEnter(this, resolvedScreenName());
            }
        }
        break;
    case QEvent::MouseMove:
        if (auto *mouseEv = static_cast<QMouseEvent *>(ev)) {
            m_pointerInside = true;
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
            updateStickyCornerConfinement(pos);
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
        m_pointerInside = false;
        releaseStickyConfinement();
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
        m_pointerInside = false;
        releaseStickyConfinement();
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

void LayerWindow::setStickyCorners(bool v)
{
    if (m_stickyCorners == v) return;
    m_stickyCorners = v;
    if (!v) {
        releaseStickyConfinement();
    } else if (m_pointerInside && m_hasLastPointerPos) {
        updateStickyCornerConfinement(m_lastPointerPos);
    }
    emit stickyCornersChanged();
}

void LayerWindow::setStickyCornerMargin(int v)
{
    const int clamped = std::clamp(v, 2, 32);
    if (m_stickyCornerMargin == clamped) return;
    m_stickyCornerMargin = clamped;
    if (m_stickyCorners && m_pointerInside && m_hasLastPointerPos) {
        updateStickyCornerConfinement(m_lastPointerPos);
    }
    emit stickyCornersChanged();
}

void LayerWindow::handleSceneGraphError(QQuickWindow::SceneGraphError error, const QString &message)
{
    if (m_graphicsFailed) {
        return;
    }
    m_graphicsFailed = true;
    releaseStickyConfinement();

    const QString scr = resolvedScreenName();
    qWarning(
        "LayerWindow[%s on %s]: scene graph error (%d): %s — hiding and tearing down surface",
        m_scope.toUtf8().constData(),
        scr.isEmpty() ? "<default>" : scr.toUtf8().constData(),
        static_cast<int>(error),
        message.toUtf8().constData()
    );

    QMetaObject::invokeMethod(
        this,
        [this, message]() {
            if (m_keyboardFocus != QLatin1String("none")) {
                m_keyboardFocus = QStringLiteral("none");
                if (auto *lsw = LayerShellQt::Window::get(this)) {
                    lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone);
                }
                emit layoutPropsChanged();
            }
            setFlag(Qt::WindowTransparentForInput, true);
            if (m_layerVisible) {
                m_layerVisible = false;
                emit layerVisibleChanged();
            }
            setVisible(false);
            emit graphicsContextFailed(message);
        },
        Qt::QueuedConnection
    );
}

void LayerWindow::releaseStickyConfinement()
{
#ifdef EXPD_HAVE_POINTER_CONSTRAINTS
    if (m_confinedPointer) {
        zwp_confined_pointer_v1_destroy(static_cast<zwp_confined_pointer_v1 *>(m_confinedPointer));
        m_confinedPointer = nullptr;
        if (s_pcState.display) {
            wl_display_flush(s_pcState.display);
        }
    }
#endif
}

void LayerWindow::updateStickyCornerConfinement(const QPointF &pos)
{
#ifdef EXPD_HAVE_POINTER_CONSTRAINTS
    if (!m_stickyCorners || !isVisible() || !m_pointerInside) {
        releaseStickyConfinement();
        return;
    }
    const auto screens = QGuiApplication::screens();
    if (screens.size() <= 1) {
        releaseStickyConfinement();
        return;
    }
    QScreen *cur = resolvedScreen();
    if (!cur) {
        releaseStickyConfinement();
        return;
    }
    const QRect curGeo = cur->geometry();
    const double w = static_cast<double>(width());
    const double h = static_cast<double>(height());
    if (w <= 0.0 || h <= 0.0 || !curGeo.isValid()) {
        releaseStickyConfinement();
        return;
    }

    auto hasOtherScreenAt = [&](const QPoint &pt) -> bool {
        for (QScreen *other : screens) {
            if (other && other != cur && other->geometry().contains(pt)) {
                return true;
            }
        }
        return false;
    };

    const double m = static_cast<double>(m_stickyCornerMargin);
    const double approach = std::max(m * 6.0, 48.0);
    const double x = pos.x();
    const double y = pos.y();

    bool shouldConfine = false;
    // Shared vertical edges: confine only inside the tiny corner band (y <= m or y >= h-1-m)
    if (x <= approach) {
        if (y <= m && hasOtherScreenAt(QPoint(curGeo.x() - 2, curGeo.y() + 1))) {
            shouldConfine = true;
        } else if (y >= (h - 1.0 - m) && hasOtherScreenAt(QPoint(curGeo.x() - 2, curGeo.y() + curGeo.height() - 2))) {
            shouldConfine = true;
        }
    }
    if (!shouldConfine && x >= (w - 1.0 - approach)) {
        if (y <= m && hasOtherScreenAt(QPoint(curGeo.x() + curGeo.width() + 2, curGeo.y() + 1))) {
            shouldConfine = true;
        } else if (y >= (h - 1.0 - m) && hasOtherScreenAt(QPoint(curGeo.x() + curGeo.width() + 2, curGeo.y() + curGeo.height() - 2))) {
            shouldConfine = true;
        }
    }
    // Shared horizontal edges: confine only inside the tiny corner band (x <= m or x >= w-1-m)
    if (!shouldConfine && y <= approach) {
        if (x <= m && hasOtherScreenAt(QPoint(curGeo.x() + 1, curGeo.y() - 2))) {
            shouldConfine = true;
        } else if (x >= (w - 1.0 - m) && hasOtherScreenAt(QPoint(curGeo.x() + curGeo.width() - 2, curGeo.y() - 2))) {
            shouldConfine = true;
        }
    }
    if (!shouldConfine && y >= (h - 1.0 - approach)) {
        if (x <= m && hasOtherScreenAt(QPoint(curGeo.x() + 1, curGeo.y() + curGeo.height() + 2))) {
            shouldConfine = true;
        } else if (x >= (w - 1.0 - m) && hasOtherScreenAt(QPoint(curGeo.x() + curGeo.width() - 2, curGeo.y() + curGeo.height() + 2))) {
            shouldConfine = true;
        }
    }

    if (shouldConfine && !m_confinedPointer) {
        auto *pc = ensurePointerConstraints();
        auto *wlApp = qApp ? qApp->nativeInterface<QNativeInterface::QWaylandApplication>() : nullptr;
        auto *wlWin = nativeInterface<QNativeInterface::Private::QWaylandWindow>();
        if (!pc || !wlApp || !wlWin) return;
        wl_surface *surface = wlWin->surface();
        wl_pointer *pointer = wlApp->pointer();
        if (!surface || !pointer) return;
        auto *confined = zwp_pointer_constraints_v1_confine_pointer(
            pc->constraints,
            surface,
            pointer,
            nullptr,
            ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT
        );
        if (confined) {
            m_confinedPointer = confined;
            zwp_confined_pointer_v1_add_listener(confined, &s_confinedListener, &m_confinedPointer);
            wl_display_flush(pc->display);
        }
    } else if (!shouldConfine && m_confinedPointer) {
        releaseStickyConfinement();
    }
#else
    Q_UNUSED(pos);
#endif
}
