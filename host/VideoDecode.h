#pragma once

#include <QImage>
#include <QSize>
#include <QString>

#include <memory>

// Returns true for supported video wallpaper container extensions (.mp4, .m4v, .webm, .mov, .mkv).
bool isVideoWallpaperPath(const QString &path);

// Decodes a representative thumbnail frame for a video wallpaper, scaled to `requestedSize`
// and cached on disk under ~/.cache/expd/video-thumbs/ for instant subsequent picker opens.
QImage decodeVideoThumbnail(const QString &path, const QSize &requestedSize);

// C-ABI callback registered with the Rust backend so palette/lock-screen poster extraction
// reuses the linked libav* decoder instead of shelling out to an external `ffmpeg` CLI binary.
extern "C" int expdExtractVideoPoster(const char *videoPath, const char *outPath);

// Streaming off-thread video frame decoder backed by FFmpeg (libavformat/libavcodec/libswscale).
// Keeps only one decoded RGB32 frame in flight at a time and loops seamlessly at EOF.
class VideoDecoder
{
public:
    VideoDecoder();
    ~VideoDecoder();

    VideoDecoder(const VideoDecoder &) = delete;
    VideoDecoder &operator=(const VideoDecoder &) = delete;

    bool open(const QString &path, const QSize &maxSize);
    void close();

    // Seeks near `seconds` (keyframe-aligned backward seek) for resuming after a paused close.
    bool seekSeconds(double seconds);
    double currentTimestampSec() const;

    // Decodes the next video frame into `outImage` (QImage::Format_RGB32) and sets `outDelayMs`
    // to the recommended presentation duration before the next frame.
    // Automatically loops back to timestamp 0 on EOF.
    bool readNextFrame(QImage &outImage, int &outDelayMs);

private:
    friend QImage decodeVideoThumbnail(const QString &path, const QSize &requestedSize);
    friend int expdExtractVideoPoster(const char *videoPath, const char *outPath);
    struct Impl;
    std::unique_ptr<Impl> m_impl;
};
