#pragma once

#include <QElapsedTimer>
#include <QMargins>
#include <QPointF>
#include <QQmlParserStatus>
#include <QQuickWindow>
#include <QRect>
#include <QRegion>
#include <QScreen>
#include <QString>
#include <QVariantList>

class ShellBridge;

class LayerWindow : public QQuickWindow, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)

    Q_PROPERTY(bool layerVisible READ layerVisible WRITE setLayerVisible NOTIFY layerVisibleChanged)
    Q_PROPERTY(bool anchorTop READ anchorTop WRITE setAnchorTop NOTIFY layoutPropsChanged)
    Q_PROPERTY(bool anchorBottom READ anchorBottom WRITE setAnchorBottom NOTIFY layoutPropsChanged)
    Q_PROPERTY(bool anchorLeft READ anchorLeft WRITE setAnchorLeft NOTIFY layoutPropsChanged)
    Q_PROPERTY(bool anchorRight READ anchorRight WRITE setAnchorRight NOTIFY layoutPropsChanged)

    Q_PROPERTY(int marginTop READ marginTop WRITE setMarginTop NOTIFY layoutPropsChanged)
    Q_PROPERTY(int marginBottom READ marginBottom WRITE setMarginBottom NOTIFY layoutPropsChanged)
    Q_PROPERTY(int marginLeft READ marginLeft WRITE setMarginLeft NOTIFY layoutPropsChanged)
    Q_PROPERTY(int marginRight READ marginRight WRITE setMarginRight NOTIFY layoutPropsChanged)

    Q_PROPERTY(int exclusiveZone READ exclusiveZone WRITE setExclusiveZone NOTIFY layoutPropsChanged)
    Q_PROPERTY(QString layer READ layer WRITE setLayer NOTIFY layoutPropsChanged)
    Q_PROPERTY(QString keyboardFocus READ keyboardFocus WRITE setKeyboardFocus NOTIFY layoutPropsChanged)
    Q_PROPERTY(QString scope READ scope WRITE setScope NOTIFY layoutPropsChanged)
    Q_PROPERTY(QScreen *targetScreen READ targetScreen WRITE setTargetScreen NOTIFY targetScreenChanged)
    Q_PROPERTY(QString targetScreenName READ targetScreenName WRITE setTargetScreenName NOTIFY targetScreenNameChanged)

    Q_PROPERTY(bool maskEnabled READ maskEnabled WRITE setMaskEnabled NOTIFY maskChanged)
    Q_PROPERTY(QRect maskRect READ maskRect WRITE setMaskRect NOTIFY maskChanged)
    Q_PROPERTY(QVariantList maskRects READ maskRects WRITE setMaskRects NOTIFY maskChanged)
    Q_PROPERTY(bool stickyCorners READ stickyCorners WRITE setStickyCorners NOTIFY stickyCornersChanged)
    Q_PROPERTY(int stickyCornerMargin READ stickyCornerMargin WRITE setStickyCornerMargin NOTIFY stickyCornersChanged)

public:
    explicit LayerWindow(QWindow *parent = nullptr);
    ~LayerWindow() override;

    static void setPointerBridge(ShellBridge *bridge);

    void classBegin() override {}
    void componentComplete() override;

    bool layerVisible() const { return m_layerVisible; }
    void setLayerVisible(bool v);

    bool anchorTop() const { return m_anchorTop; }
    void setAnchorTop(bool v);
    bool anchorBottom() const { return m_anchorBottom; }
    void setAnchorBottom(bool v);
    bool anchorLeft() const { return m_anchorLeft; }
    void setAnchorLeft(bool v);
    bool anchorRight() const { return m_anchorRight; }
    void setAnchorRight(bool v);

    int marginTop() const { return m_marginTop; }
    void setMarginTop(int v);
    int marginBottom() const { return m_marginBottom; }
    void setMarginBottom(int v);
    int marginLeft() const { return m_marginLeft; }
    void setMarginLeft(int v);
    int marginRight() const { return m_marginRight; }
    void setMarginRight(int v);

    int exclusiveZone() const { return m_exclusiveZone; }
    void setExclusiveZone(int v);

    QString layer() const { return m_layer; }
    void setLayer(const QString &v);

    QString keyboardFocus() const { return m_keyboardFocus; }
    void setKeyboardFocus(const QString &v);

    QString scope() const { return m_scope; }
    void setScope(const QString &v);

    QScreen *targetScreen() const { return screen(); }
    void setTargetScreen(QScreen *s);

    QString targetScreenName() const { return m_targetScreenName; }
    void setTargetScreenName(const QString &name);

    bool maskEnabled() const { return m_maskEnabled; }
    void setMaskEnabled(bool v);

    QRect maskRect() const { return m_maskRect; }
    void setMaskRect(const QRect &v);

    QVariantList maskRects() const { return m_maskRects; }
    void setMaskRects(const QVariantList &v);

    bool stickyCorners() const { return m_stickyCorners; }
    void setStickyCorners(bool v);

    int stickyCornerMargin() const { return m_stickyCornerMargin; }
    void setStickyCornerMargin(int v);

signals:
    void layerVisibleChanged();
    void layoutPropsChanged();
    void targetScreenChanged();
    void targetScreenNameChanged();
    void maskChanged();
    void stickyCornersChanged();
    void graphicsContextFailed(const QString &message);

protected:
    bool event(QEvent *ev) override;
    void resizeEvent(QResizeEvent *ev) override;

private:
    void applyLayerShell();
    void applyMask();
    void updateStickyCornerConfinement(const QPointF &pos);
    void releaseStickyConfinement();
    void handleSceneGraphError(QQuickWindow::SceneGraphError error, const QString &message);
    QScreen *resolvedScreen() const;
    QString resolvedScreenName() const;
    QString adjacentScreenForExit() const;

    bool m_layerVisible = false;
    bool m_anchorTop = false;
    bool m_anchorBottom = false;
    bool m_anchorLeft = false;
    bool m_anchorRight = false;

    int m_marginTop = 0;
    int m_marginBottom = 0;
    int m_marginLeft = 0;
    int m_marginRight = 0;

    int m_exclusiveZone = 0;
    QString m_layer = QStringLiteral("top");
    QString m_keyboardFocus = QStringLiteral("none");
    QString m_scope = QStringLiteral("expd");
    QString m_targetScreenName;

    bool m_maskEnabled = false;
    QRect m_maskRect;
    QVariantList m_maskRects;
    bool m_complete = false;

    bool m_hasLastPointerPos = false;
    QPointF m_lastPointerPos;
    QPointF m_lastPointerDelta;
    QElapsedTimer m_lastMoveTimer;

    bool m_stickyCorners = false;
    int m_stickyCornerMargin = 8;
    bool m_pointerInside = false;
    void *m_confinedPointer = nullptr;
    bool m_graphicsFailed = false;
};
