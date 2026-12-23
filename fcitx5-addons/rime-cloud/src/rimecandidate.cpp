/*
 * SPDX-FileCopyrightText: 2017~2017 CSSlayer <wengxt@gmail.com>
 *
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */

#include "rimecandidate.h"
#include "rimeengine.h"
#include <cstring>
#include <fcitx-utils/log.h>
#include <fcitx-utils/standardpaths.h>
#include <fcitx/candidatelist.h>
#include <fstream>
#include <memory>
#include <rime_api.h>
#include <stdexcept>

namespace fcitx::rime {

CloudCandidateWord::CloudCandidateWord(RimeEngine *engine, std::string text)
    : engine_(engine), text_(std::move(text)) {
    setText(Text{text_});
    setComment(Text{"云"});
}

void CloudCandidateWord::select(InputContext *inputContext) const {
    if (auto *state = engine_->state(inputContext)) {
        state->commitCloudCandidate(inputContext, text_);
    }
}

RimeCandidateWord::RimeCandidateWord(RimeEngine *engine,
                                     const RimeCandidate &candidate, int idx)
    : engine_(engine), idx_(idx) {
    setText(Text{candidate.text});
    if (candidate.comment && candidate.comment[0]) {
        setComment(Text{candidate.comment});
    }
}

void RimeCandidateWord::select(InputContext *inputContext) const {
    if (auto *state = engine_->state(inputContext)) {
        state->selectCandidate(inputContext, idx_, /*global=*/false);
    }
}

void RimeCandidateWord::forget(RimeState *state) const {
#ifndef FCITX_RIME_NO_DELETE_CANDIDATE
    state->deleteCandidate(idx_, /*global=*/false);
#endif
}

RimeGlobalCandidateWord::RimeGlobalCandidateWord(RimeEngine *engine,
                                                 const RimeCandidate &candidate,
                                                 int idx)
    : engine_(engine), idx_(idx) {
    setText(Text{candidate.text});
    if (candidate.comment && candidate.comment[0]) {
        setComment(Text{candidate.comment});
    }
}

void RimeGlobalCandidateWord::select(InputContext *inputContext) const {
    if (auto *state = engine_->state(inputContext)) {
        state->selectCandidate(inputContext, idx_, /*global=*/true);
    }
}

void RimeGlobalCandidateWord::forget(RimeState *state) const {
#ifndef FCITX_RIME_NO_DELETE_CANDIDATE
    state->deleteCandidate(idx_, /*global=*/true);
#endif
}

RimeCandidateList::RimeCandidateList(RimeEngine *engine, InputContext *ic,
                                     const RimeContext &context,
                                     const std::string &cloudCandidate)
    : engine_(engine), ic_(ic), hasPrev_(context.menu.page_no != 0),
      hasNext_(!context.menu.is_last_page) {
    setPageable(this);
    setBulk(this);
    setActionable(this);
#ifndef FCITX_RIME_NO_HIGHLIGHT_CANDIDATE
    setBulkCursor(this);
#endif

    const auto &menu = context.menu;

    int num_select_keys = menu.select_keys ? strlen(menu.select_keys) : 0;
    bool has_label = RIME_STRUCT_HAS_MEMBER(context, context.select_labels) &&
                     context.select_labels;

    const bool injectCloud =
        !cloudCandidate.empty() && menu.page_no == 0 && menu.num_candidates > 0;

    auto makeLabel = [&](int displayIdx) {
        std::string label;
        if (displayIdx < menu.page_size && has_label) {
            label = context.select_labels[displayIdx];
        } else if (displayIdx < num_select_keys) {
            label = std::string(1, menu.select_keys[displayIdx]);
        } else {
            label = std::to_string((displayIdx + 1) % 10);
        }
        label.append(" ");
        return Text{label};
    };

    int displayIdx = 0;
    for (int i = 0; i < menu.num_candidates; ++i) {
        if (injectCloud && i == 1) {
            labels_.emplace_back(makeLabel(displayIdx++));
            candidateWords_.emplace_back(
                std::make_unique<CloudCandidateWord>(engine, cloudCandidate));
        }

        // Skip duplicate candidate if it matches the injected cloud word.
        if (injectCloud && menu.candidates[i].text &&
            cloudCandidate == menu.candidates[i].text) {
            continue;
        }

        labels_.emplace_back(makeLabel(displayIdx));
        candidateWords_.emplace_back(
            std::make_unique<RimeCandidateWord>(engine, menu.candidates[i], i));

        if (i == menu.highlighted_candidate_index) {
            cursor_ = displayIdx;
        }
        ++displayIdx;
    }

    if (injectCloud && menu.num_candidates == 1) {
        labels_.emplace_back(makeLabel(displayIdx++));
        candidateWords_.emplace_back(
            std::make_unique<CloudCandidateWord>(engine, cloudCandidate));
    }
}

const CandidateWord &RimeCandidateList::candidateFromAll(int idx) const {
    if (idx < 0 || empty()) {
        throw std::invalid_argument("Invalid global index");
    }

    auto session = engine_->state(ic_)->session(false);
    if (!session) {
        throw std::invalid_argument("Invalid session");
    }

    auto index = static_cast<size_t>(idx);

    auto *api = engine_->api();

    RimeCandidateListIterator iter;
    if (index >= globalCandidateWords_.size()) {
        if (index >= maxSize_) {
            throw std::invalid_argument("Invalid global index");
        }
    } else {
        if (globalCandidateWords_[index]) {
            return *globalCandidateWords_[index];
        }
    }

    if (!api->candidate_list_from_index(session, &iter, idx) ||
        !api->candidate_list_next(&iter)) {
        maxSize_ = std::min(index, maxSize_);
        throw std::invalid_argument("Invalid global index");
    }

    if (index >= globalCandidateWords_.size()) {
        globalCandidateWords_.resize(index + 1);
    }
    globalCandidateWords_[index] =
        std::make_unique<RimeGlobalCandidateWord>(engine_, iter.candidate, idx);
    api->candidate_list_end(&iter);
    return *globalCandidateWords_[index];
}

int RimeCandidateList::totalSize() const { return -1; }

bool RimeCandidateList::hasAction(const CandidateWord &candidate) const {
    if (dynamic_cast<const CloudCandidateWord *>(&candidate)) {
        return false;
    }
#ifndef FCITX_RIME_NO_DELETE_CANDIDATE
    // We can always reset rime candidate's frequency.
    return true;
#else
    return false;
#endif
}

std::vector<CandidateAction>
RimeCandidateList::candidateActions(const CandidateWord & /*candidate*/) const {
    std::vector<CandidateAction> actions;
#ifndef FCITX_RIME_NO_DELETE_CANDIDATE
    CandidateAction forgetAction;
    forgetAction.setId(0);
    forgetAction.setText(_("Forget word"));
    actions.push_back(std::move(forgetAction));
#endif
    CandidateAction pinAction;
    pinAction.setId(1);
    pinAction.setText(_("Pin as custom phrase"));
    actions.push_back(std::move(pinAction));
    return actions;
}

void RimeCandidateList::triggerAction(const CandidateWord &candidate, int id) {
    if (auto state = engine_->state(ic_)) {
        if (id == 0) {
            if (const auto *rimeCandidate =
                    dynamic_cast<const RimeGlobalCandidateWord *>(&candidate)) {
                rimeCandidate->forget(state);
            } else if (const auto *rimeCandidate =
                           dynamic_cast<const RimeCandidateWord *>(
                               &candidate)) {
                rimeCandidate->forget(state);
            }
        } else if (id == 1) {
            const std::string word = candidate.text().toString();
            auto sess = state->session(false);
            const char *raw = sess ? engine_->api()->get_input(sess) : nullptr;
            const std::string code = raw ? raw : "";
            if (!word.empty() && !code.empty()) {
                auto phrasePath =
                    StandardPaths::global().userDirectory(
                        StandardPathsType::PkgData) /
                    "rime" / "custom_phrase.txt";
                std::ofstream ofs(phrasePath, std::ios::app);
                if (ofs.is_open()) {
                    ofs << "\n" << word << "\t" << code << "\t100\n";
                    ofs.close();
                    engine_->triggerDeploy();
                }
            }
        }
    }
}

#ifndef FCITX_RIME_NO_HIGHLIGHT_CANDIDATE
int RimeCandidateList::globalCursorIndex() const {
    return -1; // No API available.
}

void RimeCandidateList::setGlobalCursorIndex(int index) {
    auto session = engine_->state(ic_)->session(false);
    if (!session) {
        return;
    }
    auto *api = engine_->api();
    api->highlight_candidate(session, index);
}
#endif
} // namespace fcitx::rime
