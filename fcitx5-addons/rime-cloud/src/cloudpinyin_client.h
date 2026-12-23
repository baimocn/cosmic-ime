/*
 * SPDX-FileCopyrightText: 2026 cosmic-ime contributors
 *
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
#ifndef _FCITX_RIME_CLOUDPINYIN_CLIENT_H_
#define _FCITX_RIME_CLOUDPINYIN_CLIENT_H_

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <functional>
#include <list>
#include <mutex>
#include <optional>
#include <sqlite3.h>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

namespace fcitx::rime {

enum class CloudPinyinProvider { Google, Baidu };

class CloudPinyinClient {
public:
    using Callback =
        std::function<void(const std::string &input,
                           const std::vector<std::string> &candidates)>;

    CloudPinyinClient();
    ~CloudPinyinClient();

    CloudPinyinClient(const CloudPinyinClient &) = delete;
    CloudPinyinClient &operator=(const CloudPinyinClient &) = delete;

    // Synchronous cache lookup (0ms). Returns std::nullopt on cache miss.
    std::optional<std::vector<std::string>>
    getCached(CloudPinyinProvider provider, const std::string &pinyin);

    // Queue an asynchronous fetch with debounce. Newer requests replace older
    // pending ones so fast typing never floods the network.
    void fetchAsync(CloudPinyinProvider provider, const std::string &pinyin,
                    Callback callback);

    void clearCache();

private:
    struct PendingRequest {
        CloudPinyinProvider provider = CloudPinyinProvider::Google;
        std::string pinyin;
        Callback callback;
        std::chrono::steady_clock::time_point readyAt;
    };

    static std::string cacheKey(CloudPinyinProvider provider,
                                const std::string &pinyin);
    static std::vector<std::string> queryNetwork(CloudPinyinProvider provider,
                                                 const std::string &pinyin);
    static std::vector<std::string>
    parseGoogleResponse(const std::string &body);
    static std::vector<std::string> parseBaiduResponse(const std::string &body);

    void workerLoop();
    void initSqlite();
    std::optional<std::vector<std::string>> loadFromSqlite(const std::string &key);
    void saveToSqlite(const std::string &key,
                      const std::vector<std::string> &candidates);
    void putCache(const std::string &key,
                  const std::vector<std::string> &candidates);

    static constexpr size_t kMaxCacheEntries = 4096;
    static constexpr auto kDebounceMs = std::chrono::milliseconds(75);

    sqlite3 *db_ = nullptr;
    std::mutex dbMutex_;

    std::mutex cacheMutex_;
    std::list<std::pair<std::string, std::vector<std::string>>> lruList_;
    std::unordered_map<
        std::string,
        std::list<std::pair<std::string, std::vector<std::string>>>::iterator>
        lruMap_;

    std::mutex reqMutex_;
    std::condition_variable reqCv_;
    bool stop_ = false;
    bool hasPending_ = false;
    PendingRequest pending_;
    std::thread worker_;
};

} // namespace fcitx::rime

#endif // _FCITX_RIME_CLOUDPINYIN_CLIENT_H_
