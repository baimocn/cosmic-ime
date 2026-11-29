/*
 * SPDX-FileCopyrightText: 2021~2021 CSSlayer <wengxt@gmail.com>
 *
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 */
#ifndef _FCITX5_RIME_RIMESERVICE_H_
#define _FCITX5_RIME_RIMESERVICE_H_

#include <fcitx-utils/dbus/message.h>
#include <fcitx-utils/dbus/objectvtable.h>

namespace fcitx::rime {

class RimeEngine;
class RimeState;

class RimeService : public dbus::ObjectVTable<RimeService> {
public:
    RimeService(RimeEngine *engine);

    void setAsciiMode(bool asciiMode);
    bool isAsciiMode();
    void setSchema(const std::string &schema);
    std::string currentSchema();
    std::vector<std::string> listAllSchemas();
    std::string getDetailedStatus();
    bool getOption(const std::string &name);
    void setOption(const std::string &name, bool value);
    bool isCloudPinyinEnabled();
    void setCloudPinyin(bool enabled);
    void commitText(const std::string &text);
    void deploy();
    void sync();

private:
    RimeState *currentState();
    FCITX_OBJECT_VTABLE_METHOD(setAsciiMode, "SetAsciiMode", "b", "");
    FCITX_OBJECT_VTABLE_METHOD(isAsciiMode, "IsAsciiMode", "", "b");
    FCITX_OBJECT_VTABLE_METHOD(setSchema, "SetSchema", "s", "");
    FCITX_OBJECT_VTABLE_METHOD(currentSchema, "GetCurrentSchema", "", "s");
    FCITX_OBJECT_VTABLE_METHOD(listAllSchemas, "ListAllSchemas", "", "as");
    FCITX_OBJECT_VTABLE_METHOD(getDetailedStatus, "GetDetailedStatus", "", "s");
    FCITX_OBJECT_VTABLE_METHOD(getOption, "GetOption", "s", "b");
    FCITX_OBJECT_VTABLE_METHOD(setOption, "SetOption", "sb", "");
    FCITX_OBJECT_VTABLE_METHOD(isCloudPinyinEnabled, "IsCloudPinyinEnabled", "",
                               "b");
    FCITX_OBJECT_VTABLE_METHOD(setCloudPinyin, "SetCloudPinyin", "b", "");
    FCITX_OBJECT_VTABLE_METHOD(commitText, "CommitText", "s", "");
    FCITX_OBJECT_VTABLE_METHOD(deploy, "Deploy", "", "");
    FCITX_OBJECT_VTABLE_METHOD(sync, "Sync", "", "");

    RimeEngine *engine_;
};

} // namespace fcitx::rime

#endif // _FCITX5_RIME_RIMESERVICE_H_
