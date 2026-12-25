/**
 * Streamer Hub mode: the app picks the effects (chat votes from every platform) and the mod
 * only runs them and draws the timer bar and the poll. Protocol: see PROTOCOL.md.
 */

#include "script.h"
#include "Effects/peds.h"
#include <algorithm>

static const char* HUB_MOD_VERSION = "1.3.2-hub";
static const int HUB_PROTOCOL_VERSION = 1;

/** Instant effects stay this long in the effects list */
static const uint32_t INSTANT_EFFECT_DISPLAY_MS = 10000;

bool ChaosMod::IsAppConnected() const
{
	return wsServer && wsServer->HasClient();
}

void ChaosMod::UpdateAppConnection()
{
	bool bConnected = IsAppConnected();

	bool bHello = false;

	/** If it connects right after the check above, the hello waits for the next tick */
	if (bConnected)
	{
		ChaosMod::globalMutex.lock();
		bHello = bAppHelloPending;
		bAppHelloPending = false;
		ChaosMod::globalMutex.unlock();
	}

	if (bHello)
	{
		SendHello();
	}

	if (bConnected == bAppWasConnected)
	{
		return;
	}

	bAppWasConnected = bConnected;

	if (bConnected)
	{
		if (!bEnabled)
		{
			ToggleModStatus();
		}

		bAppSession = true;

		ShowNotification2("~COLOR_GOLD~Chaos Mod", "~q~Conectado: el chat elige los efectos", 3500,
			"scoretimer_textures", "scoretimer_generic_tick", LinearColor(249, 200, 4, 255));
	}
	else
	{
		viewerRequests.clear();
	}

	if (!bConnected && bEnabled && bAppSession)
	{
		ShowNotification2("~COLOR_PLAYER_STATUS_NEGATIVE~Chaos Mod", "~q~Desconectado: esperando a la app", 4500,
			"scoretimer_textures", "scoretimer_generic_cross", LinearColor(204, 0, 0, 255));
	}
}

void ChaosMod::ProcessAppEffects()
{
	std::vector<AppEffectRequest> requests;

	ChaosMod::globalMutex.lock();
	requests.swap(appEffectQueue);
	ChaosMod::globalMutex.unlock();

	if (!requests.empty())
	{
		bAppSession = true;
	}

	for (auto& request : requests)
	{
		ActivateAppEffect(request);
	}
}

void ChaosMod::ActivateAppEffect(const AppEffectRequest& request)
{
	auto found = EffectsMap.find(request.id);
	Effect* effect = found != EffectsMap.end() ? found->second : nullptr;

	uint32_t now = GetTickCount();
	uint32_t seconds = request.durationMs / 1000;

	if (seconds < 1)
	{
		seconds = 1;
	}

	if (!effect)
	{
		/** Not a game effect (app meta effects): only shown in the list */
		auto* display = new EffectAppDisplay(request.displayName.empty() ? request.id : request.displayName, seconds);
		appDisplayEffects.push_back(display);
		ActivateEffect(display);
		return;
	}

	if (!request.displayName.empty())
	{
		effect->name = request.displayName;
	}

	bool bActive = std::find(activeEffects.begin(), activeEffects.end(), effect) != activeEffects.end();

	if (effect->bTimed)
	{
		if (request.durationMs > 0)
		{
			effect->EffectDuration = seconds;
		}

		if (bActive)
		{
			/** Already running: restart its timer instead of activating it twice */
			effect->ActivationTime = now;
			effect->DeactivationTime = now + (effect->EffectDuration * 1000);
			return;
		}

		ActivateEffect(effect);
		return;
	}

	instantHideTimes[effect] = now + INSTANT_EFFECT_DISPLAY_MS;

	if (bActive)
	{
		prevActivatedEffect = effect;
		effect->OnActivate();
		return;
	}

	ActivateEffect(effect);
}

void ChaosMod::RemoveActiveEffect(int32_t index)
{
	if (index < 0 || index >= (int32_t)activeEffects.size())
	{
		return;
	}

	Effect* effect = activeEffects[index];

	activeEffects.erase(activeEffects.begin() + index);

	if (!effect)
	{
		return;
	}

	effect->OnDeactivate();
	instantHideTimes.erase(effect);

	auto display = std::find(appDisplayEffects.begin(), appDisplayEffects.end(), effect);

	if (display != appDisplayEffects.end())
	{
		appDisplayEffects.erase(display);

		if (prevActivatedEffect == effect)
		{
			prevActivatedEffect = nullptr;
		}

		delete static_cast<EffectAppDisplay*>(effect);
	}
}

void ChaosMod::SendHello()
{
	if (!IsAppConnected())
	{
		return;
	}

	rapidjson::Document document;
	document.SetObject();
	auto& allocator = document.GetAllocator();

	rapidjson::Value data(rapidjson::kObjectType);
	data.AddMember("version", rapidjson::StringRef(HUB_MOD_VERSION), allocator);
	data.AddMember("protocol", HUB_PROTOCOL_VERSION, allocator);
	data.AddMember("enabled", bEnabled, allocator);

	rapidjson::Value effects(rapidjson::kArrayType);

	for (auto* effect : AllEffects)
	{
		rapidjson::Value item(rapidjson::kObjectType);
		item.AddMember("id", rapidjson::Value(effect->ID.c_str(), allocator), allocator);
		item.AddMember("name", rapidjson::Value(effect->name.c_str(), allocator), allocator);
		item.AddMember("timed", effect->bTimed, allocator);
		item.AddMember("duration", effect->EffectDuration, allocator);
		effects.PushBack(item, allocator);
	}

	data.AddMember("effects", effects, allocator);

	document.AddMember("type", "hello", allocator);
	document.AddMember("data", data, allocator);

	rapidjson::StringBuffer buffer;
	rapidjson::Writer<rapidjson::StringBuffer> writer(buffer);
	document.Accept(writer);

	wsServer->SendMessageToClient(buffer.GetString());
}

void ChaosMod::SendStatus()
{
	if (!IsAppConnected())
	{
		return;
	}

	std::string msg = "{\"type\":\"status\",\"data\":{\"enabled\":";
	msg += bEnabled ? "true" : "false";
	msg += "}}";

	wsServer->SendMessageToClient(msg);
}

static void DrawHubText(const std::string& text, float x, float y, float scale, LinearColor color, bool bCenter)
{
	std::string formatted = "<font face='$title'>" + text + "</font>";

	UI::SET_TEXT_SCALE(0.0f, scale);
	UI::SET_TEXT_COLOR_RGBA(color.R, color.G, color.B, color.A);
	UI::SET_TEXT_CENTRE(bCenter);
	UI::SET_TEXT_DROPSHADOW(1, 0, 0, 0, 255);

	char* varString = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)formatted.c_str());
	varString = invoke<char*>(0xFA925AC00EB830B9, 42, (char*)"COLOR_STRING", 0, varString);

	UI::DRAW_TEXT(varString, x, y);
}

void ChaosMod::DrawAppTimer(const AppTimeState& time)
{
	/** 18px on 1080p, like the original bar */
	static const float barHeight = 18.0f / 1080.0f;

	float left = float(time.remaining) - float(GetTickCount() - time.receivedAt) / 1000.0f;

	if (left < 0.0f)
	{
		left = 0.0f;
	}

	float value = 1.0f - (left / float(time.cooldown));

	if (value < 0.0f) value = 0.0f;
	else if (value > 1.0f) value = 1.0f;

	LinearColor color(143, 6, 6, 255);

	/** Rapid fire: gold bar */
	if (time.bRapidFire)
	{
		color = LinearColor(249, 200, 4, 255);
	}

	GRAPHICS::DRAW_RECT(0.5f, barHeight / 2.0f, 1.0f, barHeight, 0, 0, 0, 168, 0, 0);
	GRAPHICS::DRAW_RECT(value / 2.0f, barHeight / 2.0f, value, barHeight, color.R, color.G, color.B, color.A, 0, 0);
}

void ChaosMod::DrawAppVotes(const AppVoteState& votes)
{
	bool bAnyName = false;
	bool bHidden = false;
	int32_t total = 0;

	for (auto& name : votes.names)
	{
		bAnyName = bAnyName || !name.empty();
	}

	/** The app sends empty names when the in-game poll is turned off */
	if (!bAnyName)
	{
		return;
	}

	for (auto vote : votes.votes)
	{
		if (vote < 0)
		{
			bHidden = true;
		}
		else
		{
			total += vote;
		}
	}

	const float x = 24.0f / 1920.0f;
	const float width = 500.0f / 1920.0f;
	const float rowHeight = 34.0f / 1080.0f;
	const float rowGap = 6.0f / 1080.0f;
	const float startY = 40.0f / 1080.0f;

	for (int32_t i = 0; i < (int32_t)votes.names.size(); i++)
	{
		if (votes.names[i].empty())
		{
			continue;
		}

		float y = startY + i * (rowHeight + rowGap);
		float centerY = y + rowHeight / 2.0f;

		bool bDecided = votes.picked > 0;
		bool bWinner = bDecided && (votes.picked & (1 << i));

		int32_t count = i < (int32_t)votes.votes.size() ? votes.votes[i] : 0;
		float share = (!bHidden && total > 0 && count > 0) ? float(count) / float(total) : 0.0f;

		/** Background, share of votes and a gold mark on the winner */
		GRAPHICS::DRAW_RECT(x + width / 2.0f, centerY, width, rowHeight, 0, 0, 0, 168, 0, 0);

		if (share > 0.0f)
		{
			GRAPHICS::DRAW_RECT(x + (width * share) / 2.0f, centerY, width * share, rowHeight, 143, 6, 6, 200, 0, 0);
		}

		if (bWinner)
		{
			GRAPHICS::DRAW_RECT(x - 3.0f / 1920.0f, centerY, 6.0f / 1920.0f, rowHeight, 249, 200, 4, 255, 0, 0);
		}

		LinearColor textColor = (bDecided && !bWinner) ? LinearColor(160, 160, 160, 220) : LinearColor(255, 255, 255, 240);

		if (bWinner)
		{
			textColor = LinearColor(249, 200, 4, 255);
		}

		DrawHubText(votes.names[i], x + 10.0f / 1920.0f, y + 4.0f / 1080.0f, 0.35f, textColor, false);

		std::string percent = bHidden ? "?%" : std::to_string(int(share * 100.0f + 0.5f)) + "%";
		DrawHubText(percent, x + width - 34.0f / 1920.0f, y + 4.0f / 1080.0f, 0.35f, textColor, true);
	}
}
