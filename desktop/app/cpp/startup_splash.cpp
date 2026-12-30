// SPDX-License-Identifier: GPL-3.0-or-later
#include "startup_splash.h"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <dwmapi.h>

#include <QtGui/QWindow>
#include <algorithm>
#include <cmath>
#include <mutex>
#include <thread>

namespace {
constexpr UINT UpdateSplash = WM_APP + 1;
constexpr UINT_PTR AnimationTimer = 1;

struct Splash {
    HWND hwnd = nullptr;
    HICON icon = nullptr;
    bool running = false;
    bool rendered = false;
    bool positioned = false;
    bool animate = true;
    RECT bounds{};
    COLORREF background = RGB(29, 29, 29);
};

Splash splash;
std::mutex splashMutex;

double ease(double t)
{
    const double left = 1.0 - std::clamp(t, 0.0, 1.0);
    return 1.0 - left * left * left;
}

LRESULT CALLBACK splash_proc(HWND hwnd, UINT message, WPARAM wParam, LPARAM lParam)
{
    // These belong to the splash message loop only.
    static ULONGLONG firstFrame = 0;
    static ULONGLONG fadeStart = 0;
    static ULONGLONG fadeDuration = 0;
    if (message == WM_PAINT) {
        PAINTSTRUCT paint{};
        const HDC dc = BeginPaint(hwnd, &paint);
        RECT area{};
        GetClientRect(hwnd, &area);
        COLORREF color;
        bool animate;
        {
            const std::lock_guard guard(splashMutex);
            color = splash.background;
            animate = splash.animate;
        }
        const auto elapsed = firstFrame ? GetTickCount64() - firstFrame : 0;
        const int nominal = MulDiv(92, GetDpiForWindow(hwnd), 96);
        const double scale = animate
            ? 0.90 + 0.10 * ease(elapsed / 300.0) + 0.06 * ease((static_cast<double>(elapsed) - 300) / 400)
            : 1.0;
        const int side = std::max(1, static_cast<int>(std::round(nominal * scale)));
        // Fill the window, then alpha-fade the small logo tile. No full-size
        // backing bitmap or Qt scene graph is needed on this thread.
        const HBRUSH bg = CreateSolidBrush(color);
        FillRect(dc, &area, bg);
        if (splash.icon && (!animate || elapsed > 0)) {
            const int x = (area.right - side) / 2;
            const int y = (area.bottom - side) / 2;
            if (animate && elapsed < 190) {
                const HDC tile = CreateCompatibleDC(dc);
                const HBITMAP bitmap = CreateCompatibleBitmap(dc, side, side);
                if (tile && bitmap) {
                    const auto old = SelectObject(tile, bitmap);
                    const RECT rect{0, 0, side, side};
                    FillRect(tile, &rect, bg);
                    DrawIconEx(tile, 0, 0, splash.icon, side, side, 0, nullptr, DI_NORMAL);
                    const BLENDFUNCTION blend{AC_SRC_OVER, 0, static_cast<BYTE>(255 * ease(elapsed / 190.0)), 0};
                    AlphaBlend(dc, x, y, side, side, tile, 0, 0, side, side, blend);
                    SelectObject(tile, old);
                }
                if (bitmap) DeleteObject(bitmap);
                if (tile) DeleteDC(tile);
            } else {
                DrawIconEx(dc, x, y, splash.icon, side, side, 0, nullptr, DI_NORMAL);
            }
        }
        DeleteObject(bg);
        EndPaint(hwnd, &paint);
        if (!firstFrame) {
            GdiFlush();
            DwmFlush();
            firstFrame = GetTickCount64();
            PostMessageW(hwnd, UpdateSplash, 0, 0);
        }
        return 0;
    }
    if (message == UpdateSplash || message == WM_TIMER) {
        bool running, ready, animate, positioned;
        RECT bounds;
        {
            const std::lock_guard guard(splashMutex);
            running = splash.running;
            ready = splash.rendered;
            animate = splash.animate;
            positioned = splash.positioned && message == UpdateSplash;
            bounds = splash.bounds;
        }
        if (!running || (ready && !animate)) {
            DestroyWindow(hwnd);
            return 0;
        }
        if (positioned) {
            SetWindowPos(hwnd, HWND_TOPMOST, bounds.left, bounds.top, bounds.right - bounds.left,
                         bounds.bottom - bounds.top, SWP_NOACTIVATE);
            InvalidateRect(hwnd, nullptr, FALSE);
        }
        if (!firstFrame) return 0;
        const auto now = GetTickCount64();
        const auto elapsed = now - firstFrame;
        if (ready && elapsed >= 300) {
            if (!fadeStart) {
                fadeStart = now;
                fadeDuration = elapsed < 700 ? std::max<ULONGLONG>(120, 700 - elapsed) : 120;
            }
            const double progress = static_cast<double>(now - fadeStart) / fadeDuration;
            if (progress >= 1.0) {
                DestroyWindow(hwnd);
                return 0;
            }
            SetLayeredWindowAttributes(hwnd, 0, static_cast<BYTE>(255 * (1 - ease(progress))), LWA_ALPHA);
        }
        if (animate && (elapsed < 700 || fadeStart)) {
            if (message == UpdateSplash) SetTimer(hwnd, AnimationTimer, 16, nullptr);
            InvalidateRect(hwnd, nullptr, FALSE);
        } else {
            KillTimer(hwnd, AnimationTimer);
            InvalidateRect(hwnd, nullptr, FALSE);
        }
        return 0;
    }
    if (message == WM_DESTROY) {
        KillTimer(hwnd, AnimationTimer);
        {
            const std::lock_guard guard(splashMutex);
            splash.hwnd = nullptr;
            splash.running = false;
        }
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, message, wParam, lParam);
}

void run_splash(int width, int height)
{
    const auto instance = GetModuleHandleW(nullptr);
    constexpr wchar_t kind[] = L"MobSync.StartupSplash";
    WNDCLASSW wc{};
    wc.hInstance = instance;
    wc.lpszClassName = kind;
    wc.lpfnWndProc = splash_proc;
    wc.hCursor = LoadCursorW(nullptr, MAKEINTRESOURCEW(32512));
    RegisterClassW(&wc);
    const auto foreground = GetForegroundWindow();
    MONITORINFO monitor{sizeof(MONITORINFO)};
    GetMonitorInfoW(MonitorFromWindow(foreground, MONITOR_DEFAULTTOPRIMARY), &monitor);
    const auto area = monitor.rcWork;
    const auto dpi = foreground ? GetDpiForWindow(foreground) : GetDpiForSystem();
    width = std::clamp(MulDiv(width > 0 ? width : 1120, dpi ? dpi : 96, 96), 1, static_cast<int>(std::max(1L, area.right - area.left)));
    height = std::clamp(MulDiv(height > 0 ? height : 740, dpi ? dpi : 96, 96), 1, static_cast<int>(std::max(1L, area.bottom - area.top)));
    const auto hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
                                      kind, L"MobSync", WS_POPUP,
                                      area.left + (area.right - area.left - width) / 2,
                                      area.top + (area.bottom - area.top - height) / 2,
                                      width, height, nullptr, nullptr, instance, nullptr);
    bool running;
    {
        const std::lock_guard guard(splashMutex);
        splash.hwnd = hwnd;
        if (!hwnd) splash.running = false;
        running = splash.running;
    }
    if (!hwnd) return;
    if (!running) {
        DestroyWindow(hwnd);
        return;
    }
    splash.icon = static_cast<HICON>(LoadImageW(instance, L"IDI_ICON1", IMAGE_ICON, 256, 256, LR_SHARED));
    SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
    // Windows 11 rounds the opaque splash like the app window.
    const DWORD round = 2;
    DwmSetWindowAttribute(hwnd, 33, &round, sizeof(round));
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    UpdateWindow(hwnd);
    MSG message{};
    while (GetMessageW(&message, nullptr, 0, 0) > 0) DispatchMessageW(&message);
}
}

void start_startup_splash(int32_t width, int32_t height, bool dark, bool animate)
{
    const std::lock_guard guard(splashMutex);
    splash.running = true;
    splash.animate = animate;
    splash.background = dark ? RGB(29, 29, 29) : RGB(248, 247, 245);
    try {
        std::thread(run_splash, width, height).detach();
    } catch (...) {
        splash.running = false;
    }
}

void stop_startup_splash()
{
    const std::lock_guard guard(splashMutex);
    splash.running = false;
    if (splash.hwnd) PostMessageW(splash.hwnd, UpdateSplash, 0, 0);
}

bool cover_startup_window(QWindow &window, const QColor &surface)
{
    {
        const std::lock_guard guard(splashMutex);
        if (!splash.running) return false;
    }
    const auto hwnd = reinterpret_cast<HWND>(window.winId());
    RECT bounds{};
    if (!GetWindowRect(hwnd, &bounds)) return false;
    const std::lock_guard guard(splashMutex);
    if (!splash.running) return false;
    splash.bounds = bounds;
    splash.positioned = true;
    splash.background = RGB(surface.red(), surface.green(), surface.blue());
    if (splash.hwnd) PostMessageW(splash.hwnd, UpdateSplash, 0, 0);
    return true;
}

void startup_window_rendered()
{
    const std::lock_guard guard(splashMutex);
    splash.rendered = true;
    if (splash.hwnd) PostMessageW(splash.hwnd, UpdateSplash, 0, 0);
}
#else
void start_startup_splash(int32_t, int32_t, bool, bool) {}
void stop_startup_splash() {}
#endif
