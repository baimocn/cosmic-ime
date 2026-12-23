/*
 * SPDX-FileCopyrightText: 2026 cosmic-ime contributors
 *
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
#include "cloudpinyin_client.h"

#include <cctype>
#include <cstdint>
#include <cstdlib>
#include <ctime>
#include <curl/curl.h>
#include <filesystem>
#include <sstream>
#include <utility>

namespace fcitx::rime {

namespace {

size_t writeCallback(char *ptr, size_t size, size_t nmemb, void *userdata) {
    auto *out = static_cast<std::string *>(userdata);
    const size_t total = size * nmemb;
    if (out->size() + total > 64 * 1024) {
        return 0; // Guard against unexpectedly large responses.
    }
    out->append(ptr, total);
    return total;
}

void appendUtf8(std::string &out, uint32_t cp) {
    if (cp <= 0x7F) {
        out.push_back(static_cast<char>(cp));
    } else if (cp <= 0x7FF) {
        out.push_back(static_cast<char>(0xC0 | ((cp >> 6) & 0x1F)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else if (cp <= 0xFFFF) {
        out.push_back(static_cast<char>(0xE0 | ((cp >> 12) & 0x0F)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    } else if (cp <= 0x10FFFF) {
        out.push_back(static_cast<char>(0xF0 | ((cp >> 18) & 0x07)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 12) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
    }
}

bool parseHex4(const std::string &s, size_t pos, uint32_t &val) {
    if (pos + 4 > s.size()) {
        return false;
    }
    val = 0;
    for (size_t i = 0; i < 4; ++i) {
        char c = s[pos + i];
        val <<= 4;
        if (c >= '0' && c <= '9') {
            val |= static_cast<uint32_t>(c - '0');
        } else if (c >= 'a' && c <= 'f') {
            val |= static_cast<uint32_t>(c - 'a' + 10);
        } else if (c >= 'A' && c <= 'F') {
            val |= static_cast<uint32_t>(c - 'A' + 10);
        } else {
            return false;
        }
    }
    return true;
}

// Parse a JSON string starting at quote index `pos` (pointing to '"').
// Advances `pos` past the closing '"'.
bool parseJsonString(const std::string &s, size_t &pos, std::string &out) {
    if (pos >= s.size() || s[pos] != '"') {
        return false;
    }
    ++pos;
    out.clear();
    while (pos < s.size()) {
        char c = s[pos++];
        if (c == '"') {
            return true;
        }
        if (c == '\\') {
            if (pos >= s.size()) {
                return false;
            }
            char esc = s[pos++];
            switch (esc) {
            case '"':
            case '\\':
            case '/':
                out.push_back(esc);
                break;
            case 'b':
                out.push_back('\b');
                break;
            case 'f':
                out.push_back('\f');
                break;
            case 'n':
                out.push_back('\n');
                break;
            case 'r':
                out.push_back('\r');
                break;
            case 't':
                out.push_back('\t');
                break;
            case 'u': {
                uint32_t cp = 0;
                if (!parseHex4(s, pos, cp)) {
                    return false;
                }
                pos += 4;
                if (cp >= 0xD800 && cp <= 0xDBFF && pos + 6 <= s.size() &&
                    s[pos] == '\\' && s[pos + 1] == 'u') {
                    uint32_t low = 0;
                    if (parseHex4(s, pos + 2, low) && low >= 0xDC00 &&
                        low <= 0xDFFF) {
                        pos += 6;
                        cp = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                    }
                }
                appendUtf8(out, cp);
                break;
            }
            default:
                out.push_back(esc);
                break;
            }
        } else {
            out.push_back(c);
        }
    }
    return false;
}

void skipWs(const std::string &s, size_t &pos) {
    while (pos < s.size() &&
           std::isspace(static_cast<unsigned char>(s[pos]))) {
        ++pos;
    }
}

std::string urlEncodeAscii(const std::string &input) {
    std::string out;
    out.reserve(input.size());
    for (unsigned char c : input) {
        if (std::isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') {
            out.push_back(static_cast<char>(c));
        }
    }
    return out;
}

} // namespace

CloudPinyinClient::CloudPinyinClient() {
    curl_global_init(CURL_GLOBAL_DEFAULT);
    initSqlite();
    worker_ = std::thread([this]() { workerLoop(); });
}

CloudPinyinClient::~CloudPinyinClient() {
    {
        std::lock_guard<std::mutex> lock(reqMutex_);
        stop_ = true;
    }
    reqCv_.notify_all();
    if (worker_.joinable()) {
        worker_.join();
    }
    std::lock_guard<std::mutex> dbLock(dbMutex_);
    if (db_) {
        sqlite3_close(db_);
        db_ = nullptr;
    }
}

void CloudPinyinClient::initSqlite() {
    const char *xdg = std::getenv("XDG_DATA_HOME");
    std::filesystem::path dir;
    if (xdg && xdg[0]) {
        dir = std::filesystem::path(xdg) / "cosmic-ime";
    } else if (const char *home = std::getenv("HOME"); home && home[0]) {
        dir = std::filesystem::path(home) / ".local/share/cosmic-ime";
    } else {
        return;
    }
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    const std::string dbPath = (dir / "cloud_cache.db").string();

    std::lock_guard<std::mutex> dbLock(dbMutex_);
    if (sqlite3_open(dbPath.c_str(), &db_) != SQLITE_OK) {
        if (db_) {
            sqlite3_close(db_);
            db_ = nullptr;
        }
        return;
    }
    sqlite3_exec(db_,
                 "PRAGMA journal_mode=WAL;"
                 "CREATE TABLE IF NOT EXISTS cloud_cache ("
                 "  key TEXT PRIMARY KEY,"
                 "  candidates TEXT NOT NULL,"
                 "  updated_at INTEGER NOT NULL"
                 ");",
                 nullptr, nullptr, nullptr);

    // Warm-load most recent 1024 entries into memory LRU.
    sqlite3_stmt *stmt = nullptr;
    if (sqlite3_prepare_v2(
            db_,
            "SELECT key, candidates FROM cloud_cache ORDER BY updated_at DESC LIMIT 1024;",
            -1, &stmt, nullptr) == SQLITE_OK) {
        while (sqlite3_step(stmt) == SQLITE_ROW) {
            const char *k = reinterpret_cast<const char *>(sqlite3_column_text(stmt, 0));
            const char *v = reinterpret_cast<const char *>(sqlite3_column_text(stmt, 1));
            if (!k || !v) {
                continue;
            }
            std::vector<std::string> cands;
            std::istringstream iss(v);
            std::string item;
            while (std::getline(iss, item, '\t')) {
                if (!item.empty()) {
                    cands.push_back(std::move(item));
                }
            }
            if (!cands.empty()) {
                putCache(k, cands);
            }
        }
        sqlite3_finalize(stmt);
    }
}

std::optional<std::vector<std::string>>
CloudPinyinClient::loadFromSqlite(const std::string &key) {
    std::lock_guard<std::mutex> dbLock(dbMutex_);
    if (!db_) {
        return std::nullopt;
    }
    sqlite3_stmt *stmt = nullptr;
    if (sqlite3_prepare_v2(db_, "SELECT candidates FROM cloud_cache WHERE key = ?;",
                           -1, &stmt, nullptr) != SQLITE_OK) {
        return std::nullopt;
    }
    sqlite3_bind_text(stmt, 1, key.c_str(), -1, SQLITE_TRANSIENT);
    std::optional<std::vector<std::string>> out;
    if (sqlite3_step(stmt) == SQLITE_ROW) {
        if (const char *v =
                reinterpret_cast<const char *>(sqlite3_column_text(stmt, 0))) {
            std::vector<std::string> cands;
            std::istringstream iss(v);
            std::string item;
            while (std::getline(iss, item, '\t')) {
                if (!item.empty()) {
                    cands.push_back(std::move(item));
                }
            }
            if (!cands.empty()) {
                out = std::move(cands);
            }
        }
    }
    sqlite3_finalize(stmt);
    return out;
}

void CloudPinyinClient::saveToSqlite(
    const std::string &key, const std::vector<std::string> &candidates) {
    std::lock_guard<std::mutex> dbLock(dbMutex_);
    if (!db_ || candidates.empty()) {
        return;
    }
    std::string joined;
    for (size_t i = 0; i < candidates.size(); ++i) {
        if (i > 0) {
            joined.push_back('\t');
        }
        joined += candidates[i];
    }
    sqlite3_stmt *stmt = nullptr;
    if (sqlite3_prepare_v2(
            db_,
            "INSERT OR REPLACE INTO cloud_cache (key, candidates, updated_at) VALUES (?, ?, ?);",
            -1, &stmt, nullptr) != SQLITE_OK) {
        return;
    }
    sqlite3_bind_text(stmt, 1, key.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_text(stmt, 2, joined.c_str(), -1, SQLITE_TRANSIENT);
    sqlite3_bind_int64(stmt, 3, static_cast<sqlite3_int64>(std::time(nullptr)));
    sqlite3_step(stmt);
    sqlite3_finalize(stmt);
}

std::string CloudPinyinClient::cacheKey(CloudPinyinProvider provider,
                                        const std::string &pinyin) {
    return (provider == CloudPinyinProvider::Google ? "G:" : "B:") + pinyin;
}

std::optional<std::vector<std::string>>
CloudPinyinClient::getCached(CloudPinyinProvider provider,
                             const std::string &pinyin) {
    const auto key = cacheKey(provider, pinyin);
    std::lock_guard<std::mutex> lock(cacheMutex_);
    auto it = lruMap_.find(key);
    if (it == lruMap_.end()) {
        return std::nullopt;
    }
    lruList_.splice(lruList_.begin(), lruList_, it->second);
    return it->second->second;
}

void CloudPinyinClient::putCache(const std::string &key,
                                 const std::vector<std::string> &candidates) {
    std::lock_guard<std::mutex> lock(cacheMutex_);
    auto it = lruMap_.find(key);
    if (it != lruMap_.end()) {
        it->second->second = candidates;
        lruList_.splice(lruList_.begin(), lruList_, it->second);
        return;
    }
    lruList_.emplace_front(key, candidates);
    lruMap_[key] = lruList_.begin();
    while (lruList_.size() > kMaxCacheEntries) {
        auto last = std::prev(lruList_.end());
        lruMap_.erase(last->first);
        lruList_.pop_back();
    }
}

void CloudPinyinClient::clearCache() {
    std::lock_guard<std::mutex> lock(cacheMutex_);
    lruMap_.clear();
    lruList_.clear();
}

void CloudPinyinClient::fetchAsync(CloudPinyinProvider provider,
                                   const std::string &pinyin,
                                   Callback callback) {
    {
        std::lock_guard<std::mutex> lock(reqMutex_);
        pending_.provider = provider;
        pending_.pinyin = pinyin;
        pending_.callback = std::move(callback);
        pending_.readyAt = std::chrono::steady_clock::now() + kDebounceMs;
        hasPending_ = true;
    }
    reqCv_.notify_one();
}

void CloudPinyinClient::workerLoop() {
    while (true) {
        PendingRequest req;
        {
            std::unique_lock<std::mutex> lock(reqMutex_);
            reqCv_.wait(lock, [this]() { return stop_ || hasPending_; });
            if (stop_) {
                break;
            }
            auto targetTime = pending_.readyAt;
            if (std::chrono::steady_clock::now() < targetTime) {
                reqCv_.wait_until(lock, targetTime, [this, targetTime]() {
                    return stop_ || pending_.readyAt != targetTime;
                });
                if (stop_) {
                    break;
                }
                if (!hasPending_ ||
                    std::chrono::steady_clock::now() < pending_.readyAt) {
                    continue;
                }
            }
            req = std::move(pending_);
            hasPending_ = false;
        }

        if (req.pinyin.empty()) {
            continue;
        }

        const auto key = cacheKey(req.provider, req.pinyin);
        std::vector<std::string> candidates;
        if (auto cached = getCached(req.provider, req.pinyin)) {
            candidates = std::move(*cached);
        } else if (auto diskCached = loadFromSqlite(key)) {
            candidates = std::move(*diskCached);
            putCache(key, candidates);
        } else {
            candidates = queryNetwork(req.provider, req.pinyin);
            if (candidates.empty()) {
                // Multi-provider automatic fallback.
                const auto fallback =
                    (req.provider == CloudPinyinProvider::Google)
                        ? CloudPinyinProvider::Baidu
                        : CloudPinyinProvider::Google;
                candidates = queryNetwork(fallback, req.pinyin);
            }
            if (!candidates.empty()) {
                putCache(key, candidates);
                saveToSqlite(key, candidates);
            }
        }

        if (!candidates.empty() && req.callback) {
            req.callback(req.pinyin, candidates);
        }
    }
}

std::vector<std::string>
CloudPinyinClient::queryNetwork(CloudPinyinProvider provider,
                                const std::string &pinyin) {
    const std::string safePinyin = urlEncodeAscii(pinyin);
    if (safePinyin.empty()) {
        return {};
    }

    std::string url;
    if (provider == CloudPinyinProvider::Google) {
        url = "https://inputtools.google.com/request?text=" + safePinyin +
              "&itc=zh-t-i0-pinyin&num=5&cp=0&cs=1&ie=utf-8&oe=utf-8";
    } else {
        url = "http://olime.baidu.com/py?input=" + safePinyin +
              "&inputtype=py&bg=0&ed=5&result=hanzi&resultcoding=utf-8"
              "&ch_en=0&clientinfo=web&version=1";
    }

    CURL *curl = curl_easy_init();
    if (!curl) {
        return {};
    }

    std::string body;
    curl_easy_setopt(curl, CURLOPT_URL, url.c_str());
    curl_easy_setopt(curl, CURLOPT_WRITEFUNCTION, writeCallback);
    curl_easy_setopt(curl, CURLOPT_WRITEDATA, &body);
    curl_easy_setopt(curl, CURLOPT_TIMEOUT_MS, 500L);
    curl_easy_setopt(curl, CURLOPT_CONNECTTIMEOUT_MS, 300L);
    curl_easy_setopt(curl, CURLOPT_NOSIGNAL, 1L);
    curl_easy_setopt(curl, CURLOPT_FOLLOWLOCATION, 1L);
    curl_easy_setopt(curl, CURLOPT_USERAGENT, "cosmic-ime/1.0");

    CURLcode res = curl_easy_perform(curl);
    long httpCode = 0;
    curl_easy_getinfo(curl, CURLINFO_RESPONSE_CODE, &httpCode);
    curl_easy_cleanup(curl);

    if (res != CURLE_OK || httpCode != 200 || body.empty()) {
        return {};
    }

    if (provider == CloudPinyinProvider::Google) {
        return parseGoogleResponse(body);
    }
    return parseBaiduResponse(body);
}

std::vector<std::string>
CloudPinyinClient::parseGoogleResponse(const std::string &body) {
    // Expected format:
    // ["SUCCESS",[["ceshi",["测试","策士",...],...]]]
    std::vector<std::string> results;
    if (body.find("\"SUCCESS\"") == std::string::npos) {
        return results;
    }

    size_t pos = body.find("[[");
    if (pos == std::string::npos) {
        return results;
    }
    pos += 2; // inside [["ceshi", [...]]
    skipWs(body, pos);
    std::string inputEcho;
    if (!parseJsonString(body, pos, inputEcho)) {
        return results;
    }
    skipWs(body, pos);
    if (pos >= body.size() || body[pos] != ',') {
        return results;
    }
    ++pos;
    skipWs(body, pos);
    if (pos >= body.size() || body[pos] != '[') {
        return results;
    }
    ++pos;

    while (pos < body.size()) {
        skipWs(body, pos);
        if (pos < body.size() && body[pos] == ']') {
            break;
        }
        std::string cand;
        if (!parseJsonString(body, pos, cand)) {
            break;
        }
        if (!cand.empty()) {
            results.push_back(std::move(cand));
        }
        skipWs(body, pos);
        if (pos < body.size() && body[pos] == ',') {
            ++pos;
        } else {
            break;
        }
    }
    return results;
}

std::vector<std::string>
CloudPinyinClient::parseBaiduResponse(const std::string &body) {
    // Expected format:
    // [[["测试",5,{"pinyin":"ce'shi"}],...]]
    std::vector<std::string> results;
    size_t pos = body.find("[[[");
    if (pos == std::string::npos) {
        return results;
    }
    pos += 2; // at first ["测试", ...]
    while (pos < body.size()) {
        skipWs(body, pos);
        if (pos >= body.size() || body[pos] == ']') {
            break;
        }
        if (body[pos] != '[') {
            break;
        }
        ++pos;
        skipWs(body, pos);
        std::string cand;
        if (parseJsonString(body, pos, cand) && !cand.empty()) {
            results.push_back(std::move(cand));
        }
        // Skip to matching ']' of this candidate tuple
        int depth = 1;
        bool inStr = false;
        while (pos < body.size() && depth > 0) {
            char c = body[pos++];
            if (inStr) {
                if (c == '\\' && pos < body.size()) {
                    ++pos;
                } else if (c == '"') {
                    inStr = false;
                }
            } else {
                if (c == '"') {
                    inStr = true;
                } else if (c == '[' || c == '{') {
                    ++depth;
                } else if (c == ']' || c == '}') {
                    --depth;
                }
            }
        }
        skipWs(body, pos);
        if (pos < body.size() && body[pos] == ',') {
            ++pos;
        }
    }
    return results;
}

} // namespace fcitx::rime
