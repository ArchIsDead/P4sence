#include <cstdint>
#include <deque>
#include <memory>
#include <string>

#include "discordpp.h"

extern "C" {
struct P4Act {
    int kind;
    int display;
    const char* name;
    const char* details;
    const char* state;
    const char* details_url;
    const char* state_url;
    const char* large_image;
    const char* large_text;
    const char* small_image;
    const char* small_text;
    const char* b1_label;
    const char* b1_url;
    const char* b2_label;
    const char* b2_url;
    uint64_t start;
    uint64_t end;
};
}

namespace {

struct Outcome {
    int ok;
    int code;
    std::string text;
};

std::shared_ptr<discordpp::Client> client;
std::deque<Outcome> outcomes;

bool has(const char* s) { return s != nullptr && *s != '\0'; }

discordpp::ActivityTypes kind_of(int k) {
    switch (k) {
        case 1:
            return discordpp::ActivityTypes::Listening;
        case 2:
            return discordpp::ActivityTypes::Watching;
        default:
            return discordpp::ActivityTypes::Playing;
    }
}

discordpp::StatusDisplayTypes display_of(int d) {
    switch (d) {
        case 1:
            return discordpp::StatusDisplayTypes::State;
        case 2:
            return discordpp::StatusDisplayTypes::Details;
        default:
            return discordpp::StatusDisplayTypes::Name;
    }
}

}

extern "C" {

void p4_init(uint64_t app_id) {
    client = std::make_shared<discordpp::Client>();
    client->SetApplicationId(app_id);
}

void p4_shutdown() {
    client.reset();
    outcomes.clear();
}

void p4_run() { discordpp::RunCallbacks(); }

void p4_clear() {
    if (client) {
        client->ClearRichPresence();
    }
}

void p4_publish(const P4Act* a) {
    if (!client) {
        return;
    }
    discordpp::Activity act;
    act.SetType(kind_of(a->kind));
    act.SetStatusDisplayType(display_of(a->display));
    if (has(a->name)) act.SetName(std::string(a->name));
    if (has(a->details)) act.SetDetails(std::string(a->details));
    if (has(a->state)) act.SetState(std::string(a->state));
    if (has(a->details_url)) act.SetDetailsUrl(std::string(a->details_url));
    if (has(a->state_url)) act.SetStateUrl(std::string(a->state_url));

    discordpp::ActivityAssets assets;
    bool any = false;
    if (has(a->large_image)) {
        assets.SetLargeImage(std::string(a->large_image));
        any = true;
    }
    if (has(a->large_text)) {
        assets.SetLargeText(std::string(a->large_text));
        any = true;
    }
    if (has(a->small_image)) {
        assets.SetSmallImage(std::string(a->small_image));
        any = true;
    }
    if (has(a->small_text)) {
        assets.SetSmallText(std::string(a->small_text));
        any = true;
    }
    if (any) {
        act.SetAssets(assets);
    }

    if (a->start != 0 || a->end != 0) {
        discordpp::ActivityTimestamps ts;
        if (a->start != 0) ts.SetStart(a->start);
        if (a->end != 0) ts.SetEnd(a->end);
        act.SetTimestamps(ts);
    }

    if (has(a->b1_label) && has(a->b1_url)) {
        discordpp::ActivityButton b;
        b.SetLabel(std::string(a->b1_label));
        b.SetUrl(std::string(a->b1_url));
        act.AddButton(b);
    }
    if (has(a->b2_label) && has(a->b2_url)) {
        discordpp::ActivityButton b;
        b.SetLabel(std::string(a->b2_label));
        b.SetUrl(std::string(a->b2_url));
        act.AddButton(b);
    }

    client->UpdateRichPresence(act, [](discordpp::ClientResult r) {
        Outcome o;
        o.ok = r.Successful() ? 1 : 0;
        o.code = static_cast<int>(r.ErrorCode());
        o.text = r.Successful() ? std::string() : r.ToString();
        outcomes.push_back(o);
    });
}

int p4_poll(int* code, char* buf, int cap) {
    if (outcomes.empty()) {
        return 0;
    }
    Outcome o = outcomes.front();
    outcomes.pop_front();
    *code = o.code;
    if (cap > 0) {
        size_t n = o.text.size() < static_cast<size_t>(cap - 1) ? o.text.size() : static_cast<size_t>(cap - 1);
        o.text.copy(buf, n);
        buf[n] = '\0';
    }
    return o.ok ? 1 : 2;
}

}
