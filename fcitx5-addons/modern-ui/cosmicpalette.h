/*
 * SPDX-FileCopyrightText: 2026 cosmic-ime contributors
 *
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
#ifndef _FCITX_UI_CLASSIC_COSMICPALETTE_H_
#define _FCITX_UI_CLASSIC_COSMICPALETTE_H_

#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <fstream>
#include <sstream>
#include <string>

namespace fcitx::classicui {

struct Rgba {
    double r = 0.0;
    double g = 0.0;
    double b = 0.0;
    double a = 1.0;
};

struct CosmicPalette {
    bool isDark = true;
    Rgba bg{0.15, 0.13, 0.14, 0.94};
    Rgba border{1.0, 1.0, 1.0, 0.13};
    Rgba divider{1.0, 1.0, 1.0, 0.08};
    Rgba accent{0.87, 0.73, 0.44, 1.0};
    Rgba hover{1.0, 1.0, 1.0, 0.09};
    Rgba cloudPill{0.87, 0.73, 0.44, 0.22};
    Rgba chevron{0.85, 0.83, 0.80, 0.85};
};

namespace detail {

inline bool parseHexColor(const std::string &hex, Rgba &out) {
    size_t pos = hex.find('#');
    if (pos == std::string::npos) {
        return false;
    }
    std::string s;
    for (size_t i = pos + 1; i < hex.size() && s.size() < 8; ++i) {
        char c = hex[i];
        if ((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') ||
            (c >= 'A' && c <= 'F')) {
            s.push_back(c);
        } else {
            break;
        }
    }
    if (s.size() != 6 && s.size() != 8) {
        return false;
    }
    auto byteAt = [&](size_t idx) -> double {
        return static_cast<double>(std::stoi(s.substr(idx, 2), nullptr, 16)) /
               255.0;
    };
    out.r = byteAt(0);
    out.g = byteAt(2);
    out.b = byteAt(4);
    out.a = (s.size() == 8) ? byteAt(6) : 1.0;
    return true;
}

inline std::string readFileString(const std::string &path) {
    std::ifstream ifs(path);
    if (!ifs.is_open()) {
        return {};
    }
    std::ostringstream oss;
    oss << ifs.rdbuf();
    return oss.str();
}

} // namespace detail

inline const CosmicPalette &currentCosmicPalette() {
    static CosmicPalette cached;
    static std::chrono::steady_clock::time_point lastRead{};
    const auto now = std::chrono::steady_clock::now();
    if (lastRead.time_since_epoch().count() != 0 &&
        now - lastRead < std::chrono::seconds(2)) {
        return cached;
    }
    lastRead = now;

    const char *homeEnv = std::getenv("HOME");
    std::string home = homeEnv ? homeEnv : "";
    std::string cosmicDir = home + "/.config/cosmic";

    bool isDark = true;
    std::string modeStr =
        detail::readFileString(cosmicDir + "/com.system76.CosmicTheme.Mode/v1/is_dark");
    if (modeStr.find("false") != std::string::npos) {
        isDark = false;
    }

    CosmicPalette p;
    p.isDark = isDark;
    if (isDark) {
        p.bg = {0.15, 0.13, 0.14, 0.94};
        p.border = {1.0, 1.0, 1.0, 0.13};
        p.divider = {1.0, 1.0, 1.0, 0.08};
        p.accent = {0.87, 0.73, 0.44, 1.0};
        p.hover = {1.0, 1.0, 1.0, 0.09};
        p.chevron = {0.88, 0.86, 0.84, 0.85};
    } else {
        p.bg = {0.985, 0.985, 0.99, 0.95};
        p.border = {0.0, 0.0, 0.0, 0.10};
        p.divider = {0.0, 0.0, 0.0, 0.07};
        p.accent = {0.23, 0.51, 0.96, 1.0};
        p.hover = {0.0, 0.0, 0.0, 0.06};
        p.chevron = {0.25, 0.25, 0.28, 0.85};
    }

    const std::string modeName = isDark ? "Dark" : "Light";
    std::string bgStr = detail::readFileString(
        cosmicDir + "/com.system76.CosmicTheme." + modeName + ".Builder/v2/bg_color");
    Rgba parsedBg;
    if (detail::parseHexColor(bgStr, parsedBg)) {
        // Keep a rich card surface slightly lifted from raw wallpaper bg.
        p.bg = {parsedBg.r, parsedBg.g, parsedBg.b, 0.94};
    }

    std::string accentStr = detail::readFileString(
        cosmicDir + "/com.system76.CosmicTheme." + modeName + "/v2/accent");
    auto basePos = accentStr.find("base:");
    if (basePos != std::string::npos) {
        Rgba parsedAccent;
        if (detail::parseHexColor(accentStr.substr(basePos, 32), parsedAccent)) {
            p.accent = {parsedAccent.r, parsedAccent.g, parsedAccent.b, 1.0};
        }
    }

    p.cloudPill = {p.accent.r, p.accent.g, p.accent.b, isDark ? 0.22 : 0.16};
    cached = p;
    return cached;
}

} // namespace fcitx::classicui

#endif // _FCITX_UI_CLASSIC_COSMICPALETTE_H_
