// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <cstdint>

void start_startup_splash(int32_t width, int32_t height, bool dark, bool animate);
void stop_startup_splash();

#ifdef _WIN32
#include <QtGui/QColor>
class QWindow;
bool cover_startup_window(QWindow &window, const QColor &surface);
void startup_window_rendered();
#endif
