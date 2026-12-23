/*
 * SPDX-FileCopyrightText: 2021~2021 CSSlayer <wengxt@gmail.com>
 *
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 */
#include "rimeservice.h"
#include "dbus_public.h"
#include "rimeengine.h"
#include "rimestate.h"

namespace fcitx::rime {

RimeService::RimeService(RimeEngine *engine) : engine_(engine) {
    auto dbus = engine->dbus();
    if (!dbus) {
        return;
    }
    auto bus = dbus->call<IDBusModule::bus>();
    bus->addObjectVTable("/rime", "org.fcitx.Fcitx.Rime1", *this);
}

RimeState *RimeService::currentState() {
    auto ic = engine_->instance()->mostRecentInputContext();
    if (!ic) {
        return nullptr;
    }
    return engine_->state(ic);
}

void RimeService::setAsciiMode(bool ascii) {
    auto *ic = engine_->instance()->mostRecentInputContext();
    if (!ascii && ic && engine_->instance()->inputMethod(ic) != "rime") {
        engine_->instance()->setCurrentInputMethod(ic, "rime", false);
    }
    if (auto *state = currentState()) {
        state->setLatinMode(ascii);
        if (ic && ic->hasFocus()) {
            engine_->instance()->showInputMethodInformation(ic);
        }
    }
}

bool RimeService::isAsciiMode() {
    bool isAscii = false;
    if (auto *state = currentState()) {
        state->getStatus([&isAscii](const RimeStatus &status) {
            isAscii = status.is_ascii_mode;
        });
    }
    return isAscii;
}

void RimeService::setSchema(const std::string &schema) {
    if (auto state = currentState()) {
        state->selectSchema(schema);
        if (auto ic = engine_->instance()->mostRecentInputContext();
            ic && ic->hasFocus()) {
            engine_->instance()->showInputMethodInformation(ic);
        }
    }
}

std::string RimeService::currentSchema() {
    std::string result;
    auto state = currentState();
    if (state) {
        state->getStatus([&result](const RimeStatus &status) {
            result = status.schema_id ? status.schema_id : "";
        });
    }
    return result;
}

std::vector<std::string> RimeService::listAllSchemas() {
    std::vector<std::string> schemas;
    if (auto api = engine_->api()) {
        RimeSchemaList list;
        list.size = 0;
        if (api->get_schema_list(&list)) {
            for (size_t i = 0; i < list.size; i++) {
                schemas.emplace_back(list.list[i].schema_id);
            }
            api->free_schema_list(&list);
        }
    }
    return schemas;
}

namespace {
std::string escapeJson(const std::string &s) {
    std::string out;
    out.reserve(s.size() + 8);
    for (char c : s) {
        switch (c) {
        case '"':
            out += "\\\"";
            break;
        case '\\':
            out += "\\\\";
            break;
        case '\n':
            out += "\\n";
            break;
        case '\r':
            out += "\\r";
            break;
        case '\t':
            out += "\\t";
            break;
        default:
            out.push_back(c);
            break;
        }
    }
    return out;
}
} // namespace

std::string RimeService::getDetailedStatus() {
    bool asciiMode = false;
    bool fullShape = false;
    bool asciiPunct = false;
    bool simplification = false;
    std::string schemaId;
    std::string schemaName;

    if (auto *state = currentState()) {
        state->getStatus([&](const RimeStatus &status) {
            asciiMode = status.is_ascii_mode != 0;
            fullShape = status.is_full_shape != 0;
            asciiPunct = status.is_ascii_punct != 0;
            simplification = status.is_simplified != 0;
            schemaId = status.schema_id ? status.schema_id : "";
            schemaName = status.schema_name ? status.schema_name : "";
        });
    }
    if (auto *ic = engine_->instance()->mostRecentInputContext();
        ic && engine_->instance()->inputMethod(ic) != "rime") {
        asciiMode = true;
    }

    const bool cloudEnabled = engine_->isCloudPinyinEnabled();
    const char *provider =
        engine_->cloudPinyinProvider() == CloudPinyinProvider::Google
            ? "Google"
            : "Baidu";

    return std::string("{\"ascii_mode\":") + (asciiMode ? "true" : "false") +
           ",\"full_shape\":" + (fullShape ? "true" : "false") +
           ",\"ascii_punct\":" + (asciiPunct ? "true" : "false") +
           ",\"simplification\":" + (simplification ? "true" : "false") +
           ",\"cloud_enabled\":" + (cloudEnabled ? "true" : "false") +
           ",\"cloud_provider\":\"" + provider + "\"" +
           ",\"schema_id\":\"" + escapeJson(schemaId) + "\"" +
           ",\"schema_name\":\"" + escapeJson(schemaName) + "\"}";
}

bool RimeService::getOption(const std::string &name) {
    if (auto *state = currentState()) {
        return state->getOption(name);
    }
    return false;
}

void RimeService::setOption(const std::string &name, bool value) {
    auto *ic = engine_->instance()->mostRecentInputContext();
    if (name == "ascii_mode" && !value && ic &&
        engine_->instance()->inputMethod(ic) != "rime") {
        engine_->instance()->setCurrentInputMethod(ic, "rime", false);
    }
    if (auto *state = currentState()) {
        state->setOption(name, value);
        if (ic && ic->hasFocus()) {
            engine_->instance()->showInputMethodInformation(ic);
            ic->updateUserInterface(UserInterfaceComponent::StatusArea);
        }
    }
}

bool RimeService::isCloudPinyinEnabled() {
    return engine_->isCloudPinyinEnabled();
}

void RimeService::setCloudPinyin(bool enabled) {
    engine_->setCloudPinyinEnabled(enabled);
}

void RimeService::commitText(const std::string &text) {
    if (text.empty()) {
        return;
    }
    if (auto *ic = engine_->instance()->mostRecentInputContext()) {
        ic->commitString(text);
    }
}

void RimeService::deploy() { engine_->triggerDeploy(); }

void RimeService::sync() { engine_->triggerSync(); }

} // namespace fcitx::rime
