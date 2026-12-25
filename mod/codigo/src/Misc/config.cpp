#include "config.h"
#include <fstream>
#include "../script.h"

/** config.json is edited by hand: a value of the wrong type must not crash the game */
static uint32_t GetUintMember(const rapidjson::Value& object, const char* key, uint32_t fallback)
{
	auto member = object.FindMember(key);
	return member != object.MemberEnd() && member->value.IsUint() ? member->value.GetUint() : fallback;
}

static bool GetBoolMember(const rapidjson::Value& object, const char* key, bool fallback)
{
	auto member = object.FindMember(key);
	return member != object.MemberEnd() && member->value.IsBool() ? member->value.GetBool() : fallback;
}

static std::string GetStringMember(const rapidjson::Value& object, const char* key)
{
	auto member = object.FindMember(key);
	return member != object.MemberEnd() && member->value.IsString() ? member->value.GetString() : "";
}

Config::Config()
{
}

Config::~Config()
{
}

void Config::Read()
{
	auto path = Config::GetFilePath();

	if (!std::filesystem::exists(path))
	{
		MessageBeep(MB_ICONERROR);
		MessageBox(NULL, "Config file not found", "Chaos Mod", MB_OK);
		return;
	}

	std::ifstream fileStream(path);

	std::string fileContent( (std::istreambuf_iterator<char>(fileStream)),
		(std::istreambuf_iterator<char>()) );

	if (!fileContent.size())
	{
		MessageBeep(MB_ICONERROR);
		MessageBox(NULL, "Failed to parse config.json", "Chaos Mod", MB_OK);
		return;
	}

	rapidjson::Document document;

	document.Parse(fileContent.c_str());

	if (document.HasParseError() || !document.IsObject())
	{
		MessageBeep(MB_ICONERROR);
		MessageBox(NULL, "Failed to parse config.json", "Chaos Mod", MB_OK);
		return;
	}

	auto* chaosMod = ChaosMod::Get();

	if (!chaosMod)
	{
		return;
	}

	/** With 0 there would be an effect on every frame */
	intervalTime = std::clamp(GetUintMember(document, "interval", chaosMod->effectsInterval), 10u, 3600u);
	chaosMod->effectsInterval = intervalTime;

	votingTime = std::min(GetUintMember(document, "votingDuration", chaosMod->effectsVoteTime), 3600u);
	chaosMod->effectsVoteTime = votingTime;

	bServer = GetBoolMember(document, "app", bServer);

	uint32_t newPort = GetUintMember(document, "port", port);

	if (newPort > 0 && newPort <= 0xFFFF)
	{
		port = newPort;
	}

	bDrawTimer = GetBoolMember(document, "drawTimer", bDrawTimer);
	bDrawVotes = GetBoolMember(document, "drawVotes", bDrawVotes);
	metaInterval = GetUintMember(document, "metaInterval", metaInterval);

	if (document.HasMember("controls"))
	{
		auto &controlsObject = document["controls"];

		if (controlsObject.IsObject())
		{
			auto parseControl = [&controlsObject](const char* keyName, uint8_t* keyPtr)
			{
				if (controlsObject.HasMember(keyName))
				{
					uint32_t keyValue = GetUintMember(controlsObject, keyName, *keyPtr);

					if (keyValue < 0xFF && keyValue != VK_MENU && keyValue != VK_CONTROL && keyValue != VK_SHIFT)
					{
						*keyPtr = uint8_t(keyValue);
					}

				}
			};

			parseControl("activate", &controls.activateMod);
			parseControl("toggleEffects", &controls.toggleEffects);
			parseControl("testEffect", &controls.testEffect);
			parseControl("instakill", &controls.instaKill);
		}
	}

	if (!document.HasMember("effects") || !document["effects"].IsArray())
	{
		return;
	}

	this->effects.clear();

	auto effectsList = document["effects"].GetArray();

	for (auto& effect : effectsList)
	{
		ConfigEffect configEffect;

		if (!effect.IsObject() || !effect.HasMember("id"))
		{
			continue;
		}

		configEffect.id = GetStringMember(effect, "id");
		configEffect.name = GetStringMember(effect, "name");
		configEffect.bEnabled = GetBoolMember(effect, "enabled", true);

		if ((configEffect.id == "spawn_twitch_viewer" || configEffect.id == "spawn_twitch_viewer_enemy") && this->bServer == false)
		{
			configEffect.bEnabled = false;
		}

		if (effect.HasMember("chance"))
		{
			configEffect.chance = GetUintMember(effect, "chance", 1);
			
			if (configEffect.chance > 10)
			{
				configEffect.chance = 10;
			}
			else if (configEffect.chance < 1)
			{
				configEffect.chance = 1;
			}
		}

		configEffect.duration = GetUintMember(effect, "duration", 0);

		effects.push_back(configEffect);

		if (!configEffect.bEnabled)
		{
			continue;
		}

		auto* effect = chaosMod->EffectsMap[configEffect.id];

		if (effect)
		{
			if (configEffect.name.size())
			{
				effect->name = configEffect.name;
			}
			
			if (configEffect.duration)
			{
				effect->EffectDuration = configEffect.duration;
			}
		}
	}
	
	if (document.HasMember("meta") && document["meta"].IsArray())
	{
		auto metaList = document["meta"].GetArray();

		for (auto& meta : metaList)
		{
			ConfigEffect configMetaEffect;

			if (!meta.IsObject() || !meta.HasMember("id"))
			{
				continue;
			}

			configMetaEffect.id = GetStringMember(meta, "id");
			configMetaEffect.name = GetStringMember(meta, "name");
			configMetaEffect.bEnabled = GetBoolMember(meta, "enabled", true);
			configMetaEffect.duration = GetUintMember(meta, "duration", 0);

			auto* metaEffect = chaosMod->MetaEffectsMap[configMetaEffect.id];
			if (metaEffect)
			{
				if (configMetaEffect.name.size())
				{
					metaEffect->name = configMetaEffect.name;
				}

				metaEffect->bEnabled = configMetaEffect.bEnabled;

				if (configMetaEffect.duration)
				{
					metaEffect->EffectDuration = configMetaEffect.duration;
				}
			}
		}
	}

}

std::filesystem::path Config::GetFilePath()
{
	/** Next to the .asi. The current folder can be another one, depending on what opened the game */
	wchar_t module[MAX_PATH] = {};
	DWORD length = GetModuleFileNameW(ChaosMod::hInstance, module, MAX_PATH);
	auto folder = std::filesystem::path(module).parent_path() / L"ChaosMod";

	if (length == 0 || length == MAX_PATH || !std::filesystem::exists(folder))
	{
		folder = std::filesystem::current_path() / L"ChaosMod";
	}

	return folder / L"config.json";
}
