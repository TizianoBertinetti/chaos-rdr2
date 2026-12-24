#include "script.h"
#include "Effects/peds.h"
#include "Effects/player.h"
#include "Effects/misc.h"
#include "Effects/vehs.h"
#include <tlhelp32.h>
#include <filesystem>
#include <fstream>

ChaosMod* ChaosMod::Singleton = nullptr;
std::mutex ChaosMod::globalMutex = std::mutex();
uint32_t ChaosMod::LastTick = 0;
uint64_t ChaosMod::ThreadID = 0;
WebSocketServer* ChaosMod::wsServer = nullptr;
HMODULE ChaosMod::hInstance = 0;

std::set<Ped> ChaosMod::pedsSet = std::set<Ped>();
std::set<Vehicle> ChaosMod::vehsSet = std::set<Vehicle>();
std::set<Entity> ChaosMod::propsSet = std::set<Entity>();

Hash ChaosMod::PlayerSkin1 = 0;
Hash ChaosMod::PlayerSkin2 = 0;

uint32_t ChaosMod::_DeltaTime = 0;
float ChaosMod::_DeltaTimeSeconds = 0.0f;

ChaosMod::ChaosMod()
{
	playerAttributesRanks[0] = playerAttributesRanks[1] = playerAttributesRanks[2] = 5;
}

ChaosMod::~ChaosMod()
{
	if (notificationData)
	{
		delete notificationData;
	}

	if (notificationDuration)
	{
		delete notificationDuration;
	}
}

void ChaosMod::ScriptMain()
{
	srand(GetTickCount());

	/** Create mod instance and activate it. The server thread may already be using the previous one */
	auto* instance = new ChaosMod();

	ChaosMod::globalMutex.lock();
	ChaosMod::Singleton = instance;
	ChaosMod::globalMutex.unlock();

	ChaosMod::Get()->Main();
}

ChaosMod* ChaosMod::Get()
{
	return ChaosMod::Singleton;
}

bool ChaosMod::IsModEnabled()
{
	return bEnabled;
}

void ChaosMod::DrawText(char* text, Vector2 position, Vector2 scale, LinearColor color, bool bCenter, int shadowSize, LinearColor shadowColor)
{
	UI::SET_TEXT_SCALE(scale.X, scale.Y);
	UI::SET_TEXT_COLOR_RGBA(color.R, color.G, color.B, color.A);
	UI::SET_TEXT_CENTRE(bCenter);
	UI::SET_TEXT_DROPSHADOW(shadowSize, shadowColor.R, shadowColor.G, shadowColor.B, shadowColor.A);;

	char* varString = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", text);

	UI::DRAW_TEXT(varString, 0.5f, 0.5f);
}

void ChaosMod::OnKeyboardMessage(DWORD key, WORD repeats, BYTE scanCode, BOOL isExtended, BOOL isWithAlt, BOOL wasDownBefore, BOOL isUpNow)
{
	if (key < 0xFF)
	{
		auto* modInstance = ChaosMod::Get();

		if (!modInstance)
		{
			return;
		}

		modInstance->keyStates[key].time = GetTickCount();
		modInstance->keyStates[key].bPressed = isUpNow;
	}
}


void ChaosMod::ToggleModStatus()
{
	bEnabled = !bEnabled;

	if (bEnabled)
	{
		config.Read();

		SyncServer();

		ResetEffectsTimeout();

		ResetMetaTimer();

		bAppSession = IsAppConnected();

		SendStatus();

		std::string effectsNumStr = "~q~Loaded ~COLOR_GOLD~" + std::to_string(AllEffects.size()) + "~q~ effects";

		ShowNotification2("~COLOR_GREEN~Chaos Mod Enabled", effectsNumStr.c_str(), 3500, "scoretimer_textures", "scoretimer_generic_tick", LinearColor(77, 170, 104, 255));
	}
	else
	{
		for (auto* effect : activeEffects)
		{
			effect->OnDeactivate();
		}

		activeEffects = {};

		for (auto* effect : appDisplayEffects)
		{
			delete effect;
		}

		appDisplayEffects.clear();
		instantHideTimes.clear();

		ChaosMod::globalMutex.lock();
		appEffectQueue.clear();
		ChaosMod::globalMutex.unlock();

		bAppSession = false;

		SendStatus();

		ShowNotification2("~COLOR_PLAYER_STATUS_NEGATIVE~Chaos Mod Disabled", "", 3500, "scoretimer_textures", "scoretimer_generic_cross", LinearColor(204, 0, 0, 255));

		for (auto ped : ChaosMod::pedsSet)
		{
			if (ENTITY::DOES_ENTITY_EXIST(ped))
			{
				ENTITY::SET_ENTITY_AS_MISSION_ENTITY(ped, false, false);
				PED::DELETE_PED(&ped);
			}
		}

		for (auto veh : ChaosMod::vehsSet)
		{
			if (ENTITY::DOES_ENTITY_EXIST(veh))
			{
				ENTITY::SET_ENTITY_AS_MISSION_ENTITY(veh, false, false);
				VEHICLE::DELETE_VEHICLE(&veh);
			}
		}

		for (auto prop : ChaosMod::propsSet)
		{
			if (ENTITY::DOES_ENTITY_EXIST(prop))
			{
				ENTITY::SET_ENTITY_AS_MISSION_ENTITY(prop, false, false);
				OBJECT::DELETE_OBJECT(&prop);
			}
		}

		ChaosMod::ResetPlayerSkin();
	}

	AUDIO::PLAY_SOUND_FRONTEND((char*)"SELECT", (char*)"HUD_SHOP_SOUNDSET", true, 0);
	
	ChaosMod::pedsSet.clear();
	ChaosMod::vehsSet.clear();
	ChaosMod::propsSet.clear();

	oldEffects.clear();

	activeMeta = nullptr;
}

void ChaosMod::ActivateEffect(Effect* effect)
{
	if (!effect)
	{
		return;
	}

	if (effect->bTimed)
	{
		effect->ActivationTime = GetTickCount();
		effect->DeactivationTime = effect->ActivationTime + (effect->EffectDuration * 1000);
	}

	prevActivatedEffect = effect;

	effect->OnActivate();

	if (effect->bIsMeta)
	{
		this->activeEffects.insert(activeEffects.begin(), effect);
	}
	else
	{
		this->activeEffects.push_back(effect);
	}
}

void ChaosMod::StopServer()
{
	if (wsServer)
	{
		ChaosMod::LogToFile("Stopping WebSockets server");

		delete wsServer;
		wsServer = nullptr;
	}
}

void ChaosMod::Main()
{
	InitWeaponHashes();
	InitWeatherHashes();
	InitEffects();

	ChaosMod::LastTick = GetTickCount();

	ChaosMod::ThreadID = GetCurrentThreadId();

	ChaosMod::Singleton->SavePlayerAttributes();
	ChaosMod::UpdatePlayerSkinHash();

	config.Read();

	std::string logStr = "Chaos Mod Loaded. Streamer Hub server: " + std::to_string(config.bServer) + ", port " + std::to_string(config.port);

	LogToFile(logStr.c_str());

	SyncServer();

	while (true)
	{
		Update();
		InputTick();
		WAIT(0);
	}

}

void ChaosMod::Update()
{
	if (GetTickCount() < notification2Data.hideTime)
	{
		RenderNotification2();
	}

	uint32_t thisTick = GetTickCount();

	ChaosMod::_DeltaTime = thisTick - ChaosMod::LastTick;
	ChaosMod::_DeltaTimeSeconds = float(float(ChaosMod::_DeltaTime) / 1000.0f);

	ChaosMod::LastTick = thisTick;

	UpdateAppConnection();

	if (!bEnabled)
	{
		/** Effects sent while the mod is off (F7) are dropped, not saved for later */
		ChaosMod::globalMutex.lock();
		appEffectQueue.clear();
		ChaosMod::globalMutex.unlock();

		return;
	}

	ProcessAppEffects();

	uint32_t now = GetTickCount();

	for (int32_t i = 0; i < activeEffects.size(); i++)
	{
		auto* effect = activeEffects[i];

		if (!effect)
		{
			continue;
		}

		if (effect->bTimed)
		{
			if (now >= effect->DeactivationTime)
			{
				bool bMeta = effect->bIsMeta;

				RemoveActiveEffect(i);
				i--;

				if (bMeta && !IsAppControlled())
				{
					ResetMetaTimer();
				}
			}
			else
			{
				effect->OnTick();
			}
		}
		else if (IsAppControlled())
		{
			/** Instant effects: shown for a while, the app has no voting phase to clear them */
			auto hide = instantHideTimes.find(effect);

			if (hide == instantHideTimes.end() || now >= hide->second)
			{
				RemoveActiveEffect(i);
				i--;
			}
		}
	}

	/** Standalone mode (no Streamer Hub): the mod picks effects by itself, like the original */
	if (!IsAppControlled())
	{
		if (timeoutVotingStartTime && !bVotingEnabled && now >= timeoutVotingStartTime)
		{
			bVotingEnabled = true;

			for (int32_t i = 0; i < activeEffects.size(); i++)
			{
				auto* effect = activeEffects[i];

				if (effect && !effect->bTimed)
				{
					RemoveActiveEffect(i);
					i--;
				}
			}
		}

		if (timeoutEndTime && now >= timeoutEndTime)
		{
			ResetEffectsTimeout();

			if (bEffectsActivatesAfterTimer)
			{
				int maxEffects = 1;
				if (activeMeta && activeMeta->ID == "combo_time")
				{
					maxEffects = 3;
				}

				auto effects = GenerateEffectsWithChances(maxEffects);
				for (auto* effect : effects)
				{
					ActivateEffect(effect);
				}

				if (!effects.empty() && effects[0])
				{
					prevActivatedEffect = effects[0];
				}
			}
		}

		if (MetaActivationTime != 0 && now >= MetaActivationTime)
		{
			MetaActivationTime = 0;

			std::vector<MetaEffect*> enabledMetaEffects;

			for (auto* effect : AllMetaEffects)
			{
				if (effect->bEnabled)
				{
					enabledMetaEffects.push_back(effect);
				}
			}

			if (enabledMetaEffects.size() != 0)
			{
				MetaEffect* effect = enabledMetaEffects[rand() % enabledMetaEffects.size()];

				ActivateEffect(effect);
				activeMeta = effect;

				if (effect->ID == "total_chaos" && !bVotingEnabled)
				{
					ResetEffectsTimeout();
				}
			}
		}
	}

	std::string twitchViewerName = "";

	ChaosMod::globalMutex.lock();

	if (!twitchViewerNameToSpawn.empty())
	{
		twitchViewerName = twitchViewerNameToSpawn;
		twitchViewerNameToSpawn = "";
	}

	ChaosMod::globalMutex.unlock();

	if (!twitchViewerName.empty())
	{
		for (auto effect : activeEffects)
		{
			if (effect->ID == "spawn_twitch_viewer" || effect->ID == "spawn_twitch_viewer_enemy")
			{
				((EffectSpawnTwitchViewer*)effect)->Spawn(twitchViewerName);
				break;
			}
		}
	}

	DrawUI();
}

void ChaosMod::InputTick()
{
	if (isKeyPressed(config.controls.activateMod))
	{
		ToggleModStatus();
	}

	if (IsModEnabled())
	{
		if (isKeyPressed(config.controls.toggleEffects))
		{
			ToggleDefaultEffectActivation();
		}

		if (isKeyPressed(config.controls.testEffect))
		{
			ToggleEffectSelection();
		}

		if (isKeyPressed(VK_LEFT))
		{
			ChangeSelectedEffect(-1);

			if (modMenu.IsVisible())
			{
				modMenu.OnKeyPressed(VK_LEFT);
			}
		}

		if (isKeyPressed(VK_RIGHT))
		{
			ChangeSelectedEffect(1);

			if (modMenu.IsVisible())
			{
				modMenu.OnKeyPressed(VK_RIGHT);
			}
		}

		if (isKeyPressed(VK_DOWN))
		{
			if (modMenu.IsVisible())
			{
				modMenu.OnKeyPressed(VK_DOWN);
			}
		}

		if (isKeyPressed(VK_UP))
		{
			if (modMenu.IsVisible())
			{
				modMenu.OnKeyPressed(VK_UP);
			}
		}

		if (isKeyPressed(VK_RETURN))
		{
			ActivateSelectedEffect();
			
			if (modMenu.IsVisible())
			{
				modMenu.OnKeyPressed(VK_RETURN);
			}
		}

		//if (isKeyPressed(VK_F12))
		//{
			//modMenu.ToggleVisibility();
		//}

		if (isKeyPressed(config.controls.instaKill))
		{
			Ped playerPed = PLAYER::PLAYER_PED_ID();

			if (ENTITY::DOES_ENTITY_EXIST(playerPed))
			{
				ENTITY::SET_ENTITY_INVINCIBLE(playerPed, false);
				ENTITY::SET_ENTITY_HEALTH(playerPed, 0, 0);
			}
		}
	}

#ifdef _DEBUG
	/** 
	 * For unknown reason, in debug mode mod breaks when trying to disable it with Ctrl+R if websocketpp loop is active
	 * So you need to press F11 first to stop the websocket server and terminate its thread
	*/
	if (isKeyPressed(VK_F11))
	{
		ChaosMod::StopServer();
	}
#endif
}

void ChaosMod::DrawUI()
{
	if (IsAppControlled())
	{
		AppTimeState time;
		AppVoteState votes;

		ChaosMod::globalMutex.lock();
		time = appTime;
		votes = appVotes;
		ChaosMod::globalMutex.unlock();

		if (IsAppConnected())
		{
			if (time.bVisible && config.bDrawTimer)
			{
				DrawAppTimer(time);
			}

			if (votes.bVisible && config.bDrawVotes)
			{
				DrawAppVotes(votes);
			}
		}
	}
	else
	{
		/** 18px on 1080p */
		static const float ProgressBarHeight = 18.0f / 1080.f;

		/** Draw progress bar background */
		GRAPHICS::DRAW_RECT(0.5f, ProgressBarHeight / 2.0f, 1.0f, ProgressBarHeight, 0, 0, 0, 168, 0, 0);

		float effectTimeoutValue = float(float(GetTickCount() - timeoutStartTime) / float(timeoutEndTime - timeoutStartTime));

		if (effectTimeoutValue < 0.0f) effectTimeoutValue = 0.0f;
		else if (effectTimeoutValue > 1.0f) effectTimeoutValue = 1.0f;

		LinearColor color(143, 6, 6, 255);

		if (activeMeta && activeMeta->ID == "total_chaos")
		{
			LinearColor startColor(143, 6, 6, 240);
			LinearColor endColor(249, 200, 4, 240);

			float alpha = ((sin(metaEffectColorSinX) + 1.0f) / 2.0f);

			color.R = Lerp(startColor.R, endColor.R, alpha);
			color.G = Lerp(startColor.G, endColor.G, alpha);
			color.B = Lerp(startColor.B, endColor.B, alpha);
		}

		/** Draw progress bar foreground */
		GRAPHICS::DRAW_RECT(effectTimeoutValue / 2.0f, ProgressBarHeight / 2.0f, effectTimeoutValue, ProgressBarHeight, color.R, color.G, color.B, color.A, 0, 0);
	}

	for (int32_t i = 0; i < activeEffects.size(); i++)
	{
		DrawEffectInUI(activeEffects[i], i);
	}

	if (bEffectSelectionVisible)
	{
		auto* Effect = AllEffects[debugSelectedEffectIndex];

		std::string debugText = "<font face='$title'>";
		debugText += "[DEBUG] Effect to activate: \n[" + std::to_string(debugSelectedEffectIndex+1) + "] " + Effect->name;
		debugText += "</font>";

		UI::SET_TEXT_SCALE(0.0f, 0.5f);
		UI::SET_TEXT_COLOR_RGBA(255, 255, 255, 240);
		UI::SET_TEXT_CENTRE(1);
		UI::SET_TEXT_DROPSHADOW(1, 0, 0, 0, 255);

		char* varString = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)debugText.c_str());
		varString = invoke<char*>(0xFA925AC00EB830B9, 42, (char*)"COLOR_STRING", 0, varString);

		UI::DRAW_TEXT(varString, 0.5f, 0.5f);
	}

	if (modMenu.IsVisible())
	{
		modMenu.Draw();
	}
}

bool ChaosMod::isKeyPressed(uint8_t key)
{
	bool bPressed = keyStates[key].bPressed && GetTickCount() < keyStates[key].time + 100;

	if (bPressed)
	{
		keyStates[key].bPressed = false;
		keyStates[key].time = 0;
	}
	
	return bPressed;
}

void ChaosMod::ResetEffectsTimeout()
{
	bVotingEnabled = false;

	timeoutStartTime = GetTickCount();

	int _effectsInterval = effectsInterval;

	bool bTotalChaos = activeMeta && activeMeta->ID == "total_chaos";

	if (bTotalChaos)
	{
		_effectsInterval = 15;
	}

	timeoutEndTime = timeoutStartTime + (_effectsInterval * 1000);

	int _effectsVoteTime = _effectsInterval / 2;

	if (bTotalChaos)
	{
		_effectsVoteTime = _effectsInterval - 2;
	}

	timeoutVotingStartTime = timeoutEndTime - (_effectsVoteTime * 1000);
}

void ChaosMod::DrawEffectInUI(Effect* effect, int32_t index)
{
	if (!effect)
	{
		return;
	}

	float X = 1690.0f / 1920.0f;
	float minY = 378.0f;
	float margin = 52.0f;
	float Y = (minY + (index * margin)) / 1080.0f;

	if (effect->bTimed && !effect->bIsFake)
	{
		float progressBarValue = 1.0f - (((float)GetTickCount() - (float)effect->ActivationTime) / ((float)effect->DeactivationTime - (float)effect->ActivationTime));
		float progressBarWidth = (400.0f / 1920.0f);
		float progressBarX = X - (((1.0f - (progressBarValue)) / 2.0f) * progressBarWidth);
		GRAPHICS::DRAW_RECT(progressBarX, Y, (progressBarWidth) * progressBarValue, 40.0f / 1080.0f, 0, 0, 0, 185, 0, 0);
	}

	UI::SET_TEXT_SCALE(0.0f, 0.35f);

	if (effect->bIsMeta)
	{
		LinearColor startColor(239, 86, 86, 240);

		LinearColor endColor(249, 200, 4, 240);

		metaEffectColorSinX += ChaosMod::GetDeltaTimeSeconds() * 5.0f;

		float alpha = ((sin(metaEffectColorSinX) + 1.0f) / 2.0f);

		LinearColor color;
		
		color.R = Lerp(startColor.R, endColor.R, alpha);
		color.G = Lerp(startColor.G, endColor.G, alpha);
		color.B = Lerp(startColor.B, endColor.B, alpha);
		
		UI::SET_TEXT_COLOR_RGBA(color.R, color.G, color.B, 240);
	}
	else
	{
		UI::SET_TEXT_COLOR_RGBA(255, 255, 255, 240);
	}

	UI::SET_TEXT_CENTRE(1);
	UI::SET_TEXT_DROPSHADOW(1, 0, 0, 0, 255);

	std::string effectName = "<font face='$title'>";
	
	if (effect->bIsMeta)
	{
		effectName += "[META] ";
	}
	
	effectName += effect->name + "</font>";
		
	char* varString = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)effectName.c_str());

	varString = invoke<char*>(0xFA925AC00EB830B9, 42, (char*)"COLOR_STRING", 0, varString);

	UI::DRAW_TEXT(varString, X, Y - 0.0125f);
}

void ChaosMod::InitEffects()
{
	AllEffects = {
		new EffectSpawnSoldier(),
		new EffectSpawnLenny(),
		new EffectSpawnDrunkardJon(),
		new EffectSpawnChicken(),
		new EffectLaunchPlayerUp(),
		new EffectSpawnHotchkissCannon(),
		new EffectKidnapping(),
		new EffectSpawnHorse(),
		new EffectTeleportEverything(),
		new EffectSpawnWagon(),
		new EffectSpawnMule(),
		new EffectSpawnDonkey(),
		new EffectSpawnSerialKiller(),
		new EffectToTheStars(),
		new EffectSnowstorm(),
		new EffectThunderstorm(),
		new EffectGivePlayerMoney(),
		new EffectBankruptcy(),
		new EffectSpawnVampire(),
		new EffectGiveRifle(),
		new EffectGiveRevolver(),
		new EffectRemoveAllWeapons(),
		new EffectNoAmmo(),
		new EffectDropWeapon(),
		new EffectHealPlayer(),
		new EffectAlmostDead(),
		new EffectRestoreStamina(),
		new EffectFlipAllVehs(),
		new EffectGiantPeds(),
		new EffectAllPedsWannaKillPlayer(),
		new EffectSpawnMiniDonkey(),
		new EffectSpawnGiantDonkey(),
		new EffectRagdoll(),
		new EffectRagdollEveryone(),
		new EffectSpawnGiantCop(),
		new EffectLaunchPedsUp(),
		new EffectInvertedGravity(),
		new EffectDoomsday(),
		new EffectGiveRandomWeapon(),
		new EffectSetDrunk(),
		new EffectSpawnAngryDwarf(),
		new EffectSpawnAngrySkeleton(),
		new EffectSpawnCompanionBertram(),
		new EffectPlayIntro(),
		new EffectSetRandomWeather(),
		new EffectSetSunnyWeather(),
		new EffectSetRainyWeather(),
		new EffectSetRapidWeather(),
		new EffectSetTimeMorning(),
		new EffectSetTimeNight(),
		new EffectSetRandomTime(),
		new EffectClearPursuit(),
		new EffectIncreaseBounty(),
		new EffectSpawnFrozenCouple(),
		new EffectEarthquake(),
		new EffectRemoveCurrentVehicle(),
		new EffectMinecartRain(),
		new EffectGiveLasso(),
		new EffectFullAcceleration(),
		new EffectEveryoneIsInvincible(),
		new EffectEveryoneExitsVehs(),
		new EffectSetPlayerIntoRandomVeh(),
		new Effect120FOV(),
		new EffectSpawnRobot(),
		new EffectSpawnHotAirBalloon(),
		new EffectSpawnLassoGuy(),
		new EffectIgnitePlayersWagon(),
		new EffectIgniteNearbyWagons(),
		new EffectIgnitePlayer(),
		new EffectIgniteNearbyPeds(),
		new EffectLightningOnce(),
		new EffectKickflip(),
		new EffectSpawnCanoe(),
		new EffectHorsesRain(),
		new EffectLightningEnemy(),
		new EffectLightningWeapons(),
		new EffectSkyrimIntro(),
		new EffectCowSkin(),
		new EffectDwarfSkin(),
		new EffectPigSkin(),
		new EffectRatSkin(),
		new EffectTurtleSkin(),
		new EffectSpawnParrotCompanion(),
		new EffectHonorGood(),
		new EffectHonorBad(),
		new EffectHonorReset(),
		new EffectSpawnShireHorse(),
		new EffectAltTab(),
		new EffectPlayerSleep(),
		new EffectPlayerIsMinion(),
		new EffectTeleportToWaypoint(),
		new EffectRemoveWeaponFromEveryone(),
		new EffectUndeadNightmare(),
		new EffectBloodTrails(),
		new EffectDetachWheels(),
		new EffectExplosiveWeapons(),
		new EffectSetFoggyWeather(),
		new EffectGhostTown(),
		new EffectSpawnDogCompanion(),
		new EffectSpawnCatCompanion(),
		new EffectSetPedsIntoPlayerVehicle(),
		new EffectSetRandomWalkStyle(),
		new EffectTeleportWeapons(),
		new EffectGiveSniperRifle(),
		new EffectGiveDynamite(),
		new EffectThrowingKnives(),
		new EffectSpawnBearCompanion(),
		new EffectTeleportFewMeters(),
		new EffectBlackingOut(),
		new EffectRandomClothes(),
		new EffectSpawnAngryCorpse(),
		new EffectFastPlayersWagon(),
		new EffectSpawnAngryCaveman(),
		new EffectSpawnAngryTwin(),
		new EffectMostWanted(),
		new EffectSpawnUFO(),
		new EffectGravityField(),
		new EffectPigWeapons(),
		new EffectSpawnAngryCowboy(),
		new EffectSpawnUndeadBoss(),
		new EffectSpawnGrieferMicah(),
		new EffectSetWinterOutfit(),
		new EffectGamespeedx02(),
		new EffectGamespeedx05(),
		new EffectSuperJump(),
		new EffectDisableLeftRight(),
		new EffectDisableForwardBackward(),
		new EffectDisableAllMovements(),
		new EffectDisableSprintJump(),
		new EffectDisableAttackButton(),
		new EffectDisableAiming(),
		new EffectRandomWheelsDetaching(),
		new EffectRainingPigs(),
		new EffectRandomHonor(),
		new EffectDutchStealsPlayersVeh(),
		new EffectSpawnPredator(),
		new EffectInvertVelocity(),
		new EffectIncreaseVelocity(),
		new EffectBunnyhop(),
		new EffectEyeDisorder(),
		new EffectPedsBhop(),
		new EffectPedsSpin(),
		new EffectBirdSkin(),
		new EffectBodySwap(),
		new EffectCloneEnemy(),
		new EffectPedsFollowPlayer(),
		new EffectPedsFleeing(),
		new EffectPlayerSpin(),
		new EffectRainbow(),
		new EffectPlayerLosesWeight(),
		new EffectPlayerGainsWeight(),
		new EffectSetRandomHat(),
		new EffectHealNearbyPeds(),
		new EffectReviveDeadPeds(),
		new EffectGravityGun(),
		new EffectSpawnAngryTommy(),
		new EffectDisableDeadEye(),
		new EffectPartyTime(),
		new EffectSetRandomVelocity(),
		new EffectExplodeNearbyPeds(),
		new EffectNearbyPedIsCompanion(),
		new EffectEveryoneRagdollsWhenShot(),
		new EffectNearbyPedIsEnemy(),
		new EffectExplosiveCombat(),
		new EffectGiveEveryoneRifle(),
		new EffectTimelapse(),
		new EffectNoHUD(),
		new EffectFirstPerson(),
		new EffectTopDownCamera(),
		new EffectAgitateHorse(),
		new EffectODriscolls(),
		new EffectInsaneGravity(),
		new EffectUpsideDownCamera(),
		new EffectOneHitKO(),
		new EffectBanditoKidnapsPlayer(),
		new EffectTpRandomLocation(),
		new EffectFakeTeleport(),
		new EffectSpawnRandomVeh(),
		new EffectHorsesAreDonkeys(),
		new EffectSpawnTwitchViewer(),
		new EffectSpawnTwitchViewerEnemy(),
		new EffectPlayerInvisible(),
		new EffectGiantPlayer(),
		new EffectTinyPlayer(),
		new EffectIgniteHorse(),
		new EffectGiantHorse(),
		new EffectInvisibleHorse(),
		new EffectSetHurricaneWeather(),
		new EffectSetSandstormWeather(),
		new EffectSetHailWeather(),
		new EffectEveryoneIsLenny(),
		new EffectShadesOfGray(),
		new EffectPotatoMode(),
		new EffectSpawnExtremeEvilMicah(),
		new EffectOilWagonsRain()
	};

	EffectsMap.clear();

	for (auto* effect : AllEffects)
	{
		EffectsMap.emplace(effect->ID, effect);
	}

	AllMetaEffects = {
		new MetaEffectTotalChaos(),
		new MetaEffectComboTime()
	};

	MetaEffectsMap.clear();

	for (auto* effect : AllMetaEffects)
	{
		MetaEffectsMap.emplace(effect->ID, effect);
	}
}

void ChaosMod::ToggleDefaultEffectActivation()
{
	MessageBeep(MB_OK);

	bEffectsActivatesAfterTimer = !bEffectsActivatesAfterTimer;
}

void ChaosMod::ToggleEffectSelection()
{
	bEffectSelectionVisible = !bEffectSelectionVisible;
}

void ChaosMod::ChangeSelectedEffect(int value)
{
	if (debugSelectedEffectIndex == 0 && value == -1)
	{
		debugSelectedEffectIndex = AllEffects.size() - 1;
		AUDIO::PLAY_SOUND_FRONTEND((char*)"NAV_LEFT", (char*)"Ledger_Sounds", true, 0);
	}
	else
	{
		debugSelectedEffectIndex += value;

		if (debugSelectedEffectIndex >= AllEffects.size())
		{
			debugSelectedEffectIndex = 0;
		}

		AUDIO::PLAY_SOUND_FRONTEND((char*)"NAV_RIGHT", (char*)"Ledger_Sounds", true, 0);

	}
}

void ChaosMod::ActivateSelectedEffect()
{
	if (bEffectSelectionVisible)
	{
		auto* effect = AllEffects[debugSelectedEffectIndex];

		if (effect)
		{
			ActivateEffect(effect);
		}

		bEffectSelectionVisible = false;

		AUDIO::PLAY_SOUND_FRONTEND((char*)"INFO", (char*)"HUD_SHOP_SOUNDSET", true, 0);
	}
}

void ChaosMod::ShowNotification(const char* title, const char* subtitle, const char* iconDict, const char* iconName, int32_t durationMs, const char* iconColor)
{
	if (!notificationDuration)
	{
		notificationDuration = new NotificationDuration();
	}

	if (!notificationData)
	{
		notificationData = new NotificationData();
	}

	notificationDuration->ms = durationMs;

	if (strlen(iconColor) == 0)
	{
		iconColor = "COLOR_PURE_WHITE";
	}

	notificationData->title = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)title);
	notificationData->subtitle = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)subtitle);

	notificationData->iconDict = GAMEPLAY::GET_HASH_KEY((char*)iconDict);
	notificationData->icon = GAMEPLAY::GET_HASH_KEY((char*)iconName);
	notificationData->iconColor = GAMEPLAY::GET_HASH_KEY((char*)iconColor);

	if (!TEXTURE::HAS_STREAMED_TEXTURE_DICT_LOADED((char*)iconDict))
	{
		TEXTURE::REQUEST_STREAMED_TEXTURE_DICT((char*)iconDict, 0);
		WAIT(1000);
	}

	/** _UI_FEED_POST_SAMPLE_TOAST */
	UIUNK::_0x26E87218390E6729((Any*)notificationDuration, (Any*)notificationData, 1, 1);

	TEXTURE::SET_STREAMED_TEXTURE_DICT_AS_NO_LONGER_NEEDED((char*)iconDict);
}

void ChaosMod::ShowNotification2(const char* title, const char* subtitle, uint32_t durationMs, const char* iconDict, const char* iconName, LinearColor iconColor)
{
	notification2Data.bSubtitleExists = strlen(subtitle) != 0;
	notification2Data.title = "<font face='$title'>";
	notification2Data.title += title;
	notification2Data.title += "</font>";

	notification2Data.subtitle = "<font face='$body2'>";
	notification2Data.subtitle += subtitle;
	notification2Data.subtitle += "</font>";

	notification2Data.hideTime = GetTickCount() + durationMs;
	notification2Data.showTime = GetTickCount();

	if (!TEXTURE::HAS_STREAMED_TEXTURE_DICT_LOADED((char*)iconDict))
	{
		TEXTURE::REQUEST_STREAMED_TEXTURE_DICT((char*)iconDict, 0);
		WAIT(100);
	}

	if (!TEXTURE::HAS_STREAMED_TEXTURE_DICT_LOADED((char*)"feeds"))
	{
		TEXTURE::REQUEST_STREAMED_TEXTURE_DICT((char*)"feeds", 0);
		WAIT(100);
	}

	notification2Data.icon.dict = iconDict;
	notification2Data.icon.name = iconName;
	notification2Data.iconColor = iconColor;

}

void ChaosMod::RenderNotification2()
{
	float yOffset = 0.35f;

	float opacity = 1.0f;
	uint32_t timeNow = GetTickCount();

	const uint32_t fadeTime = 300;

	if (timeNow < notification2Data.showTime + fadeTime)
	{
		opacity = float(timeNow - notification2Data.showTime) / float(notification2Data.showTime + fadeTime - notification2Data.showTime);
	}
	else if (timeNow > notification2Data.hideTime - fadeTime)
	{
		uint32_t start = notification2Data.hideTime - fadeTime;
		opacity = 1.0f-(float(timeNow - start) / float(notification2Data.hideTime - start));
	}

	if (opacity < 0.0f)
	{
		opacity = 0.0f;
	}
	else if (opacity > 1.0f)
	{
		opacity = 1.0f;
	}

	uint8_t alpha = uint8_t(255.0f * opacity);

	if (!TEXTURE::HAS_STREAMED_TEXTURE_DICT_LOADED((char*)notification2Data.icon.dict))
	{
		TEXTURE::REQUEST_STREAMED_TEXTURE_DICT((char*)notification2Data.icon.dict, 0);
		WAIT(100);
	}

	if (!TEXTURE::HAS_STREAMED_TEXTURE_DICT_LOADED((char*)"feeds"))
	{
		TEXTURE::REQUEST_STREAMED_TEXTURE_DICT((char*)"feeds", 0);
		WAIT(100);
	}

	GRAPHICS::DRAW_SPRITE((char*)"feeds", (char*)"help_text_bg", 0.5f, 0.5f + yOffset, 512.0f / 1920.0f, 128.0f / 1080.0f, 0.0f, 0, 0, 0, alpha, false);

	/** Icon color */
	LinearColor iconC = notification2Data.iconColor;
	iconC.A = uint8_t(float(iconC.A) * opacity);

	GRAPHICS::DRAW_SPRITE((char*)notification2Data.icon.dict, (char*)notification2Data.icon.name, 0.41f, 0.5f + yOffset, 0.05f, 96.0f / 1080.0f, 0.0f, iconC.R, iconC.G, iconC.B, iconC.A, false);

	UI::SET_TEXT_SCALE(0.0f, 0.5f);
	UI::SET_TEXT_COLOR_RGBA(255, 255, 255, alpha);
	UI::SET_TEXT_CENTRE(false);
	UI::SET_TEXT_DROPSHADOW(0, 0, 0, 0, 0);
	
	float textY = 0.5f;

	if (notification2Data.bSubtitleExists)
	{
		textY = 0.46f;
	}
	else
	{
		textY = 0.48f;
	}

	notification2Data.__titleVarStr = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)notification2Data.title.c_str());
	notification2Data.__titleVarStr = invoke<const char*>(0xFA925AC00EB830B9, 42, (char*)"COLOR_STRING", 0, notification2Data.__titleVarStr);

	UI::DRAW_TEXT((char*)notification2Data.__titleVarStr, 0.44f, textY + yOffset);

	if (notification2Data.bSubtitleExists)
	{
		UI::SET_TEXT_SCALE(0.0f, 0.4f);
		UI::SET_TEXT_COLOR_RGBA(255, 255, 255, alpha);
		UI::SET_TEXT_CENTRE(false);
		UI::SET_TEXT_DROPSHADOW(0, 0, 0, 0, 0);

		auto subtitle = GAMEPLAY::CREATE_STRING(10, (char*)"LITERAL_STRING", (char*)notification2Data.subtitle.c_str());
		subtitle = invoke<char*>(0xFA925AC00EB830B9, 42, (char*)"COLOR_STRING", 0, subtitle);

		UI::DRAW_TEXT((char*)subtitle, 0.44f, 0.5f + yOffset);
	}
}

void ChaosMod::UpdatePlayerSkinHash()
{
	static Hash playerSkinArthur = GAMEPLAY::GET_HASH_KEY((char*)"Player_Zero");
	static Hash playerSkinJohn = GAMEPLAY::GET_HASH_KEY((char*)"Player_Three");

	uint64_t* ptr1 = getGlobalPtr(0x28) + 0x27;
	uint64_t* ptr2 = getGlobalPtr(0x1D890E) + 2;

	if (*ptr1 == playerSkinArthur || *ptr1 == playerSkinJohn)
	{
		ChaosMod::PlayerSkin1 = *ptr1;
		ChaosMod::PlayerSkin2 = *ptr2;
	}
}

void ChaosMod::ResetPlayerSkin()
{
	Hash currentSkin = ENTITY::GET_ENTITY_MODEL(PLAYER::PLAYER_PED_ID());

	static Hash playerSkinArthur = GAMEPLAY::GET_HASH_KEY((char*)"Player_Zero");
	static Hash playerSkinJohn = GAMEPLAY::GET_HASH_KEY((char*)"Player_Three");

	if (currentSkin == playerSkinArthur || currentSkin == playerSkinJohn)
	{
		return;
	}

	LoadModel(ChaosMod::PlayerSkin1);

	PLAYER::SET_PLAYER_MODEL(PLAYER::PLAYER_ID(), ChaosMod::PlayerSkin1, 1);
	*getGlobalPtr(0x23) = PLAYER::PLAYER_PED_ID();

	uint64_t* ptr1 = getGlobalPtr(0x28) + 0x27;
	uint64_t* ptr2 = getGlobalPtr(0x1D890E) + 2;

	*ptr1 = ChaosMod::PlayerSkin1;
	*ptr2 = ChaosMod::PlayerSkin2;
	Ped playerPed = PLAYER::PLAYER_PED_ID();
	*getGlobalPtr(0x23) = playerPed;

	ENTITY::SET_ENTITY_COLLISION(playerPed, true, true);
	ENTITY::SET_ENTITY_DYNAMIC(playerPed, true);

	Singleton->RestorePlayerAttributes();
}

void ChaosMod::SyncServer()
{
	if (wsServer && (!config.bServer || wsServer->GetPort() != config.port || !wsServer->IsListening()))
	{
		StopServer();
	}

	if (wsServer || !config.bServer)
	{
		return;
	}

	wsServer = new WebSocketServer();

	if (!wsServer->Start(uint16_t(config.port)))
	{
		std::string text = "~q~El puerto " + std::to_string(config.port) + " est\xC3\xA1 ocupado: cerr\xC3\xA1 lo que lo usa y apret\xC3\xA1 F7 dos veces";
		ShowNotification2("~COLOR_PLAYER_STATUS_NEGATIVE~Chaos Mod", text.c_str(), 8000,
			"scoretimer_textures", "scoretimer_generic_cross", LinearColor(204, 0, 0, 255));
	}
}

std::vector<Effect*> ChaosMod::GenerateEffectsWithChances(uint32_t maxEffects)
{
	std::vector<Effect*> effects;
	std::vector<uint16_t> effectsIndices = {};
	std::set<std::string> oldEffectIDs;

	for (auto oldEffect : oldEffects)
	{
		oldEffectIDs.insert(oldEffect->ID);
	}

	for (uint32_t i = 0; i < config.effects.size(); i++)
	{
		ConfigEffect& configEffect = config.effects[i];

		/**
		 * Skip this effect if it was disabled by user or activated in the previous time 
		 */
		if (!configEffect.bEnabled || oldEffectIDs.contains(configEffect.id) || (prevActivatedEffect && prevActivatedEffect->ID == configEffect.id))
		{
			continue;
		}

		configEffect.chance = configEffect.chance < 1 ? 1 : (configEffect.chance > 10 ? 10 : configEffect.chance);

		effectsIndices.insert(effectsIndices.end(), configEffect.chance, i);
	}

	for (uint32_t i = 0; i < maxEffects; i++)
	{
		if (effectsIndices.empty())
		{
			break;
		}

		uint32_t randomIndex = rand() % effectsIndices.size();
		uint16_t effectIndex = effectsIndices[randomIndex];

		ConfigEffect configEffect = config.effects[effectIndex];

		auto* effect = EffectsMap[configEffect.id];

		if (effect)
		{
			effects.push_back(effect);
		}

		if (maxEffects == 1)
		{
			break;
		}

		/**
		 * Find a first index of the effect in effectsIndices list, then delete all of this effect's indices
		 * Effects will not be repeated in the output array if we do this
		 */
		uint32_t effectIndexStart = randomIndex;

		for (int i = randomIndex; i >= 0; i--)
		{
			if (effectsIndices[i] == effectIndex)
			{
				effectIndexStart = i;
			}
		}
		effectsIndices.erase(effectsIndices.begin() + effectIndexStart, effectsIndices.begin() + (effectIndexStart + configEffect.chance) );
	}

	return effects;
}

void ChaosMod::LogToFile(const char* str)
{
	if (!ChaosMod::Singleton || !ChaosMod::Singleton->config.bServer)
	{
		return;
	}

	static std::mutex logMutex;
	std::lock_guard<std::mutex> lock(logMutex);

	/** A new file every time the game starts */
	static std::ofstream outFile(Config::GetFilePath().replace_filename(L"chaos.log"));

	outFile << str << std::endl;
}

void ChaosMod::ResetMetaTimer()
{
	if (config.metaInterval == 0)
	{
		MetaActivationTime = 0;
	}
	else
	{
		MetaActivationTime = GetTickCount() + (config.metaInterval * 1000);
	}

	activeMeta = nullptr;
	metaEffectColorSinX = 0.0f;
}

bool ChaosMod::RequestTwitchViewerNameToSpawn()
{
	if (!IsAppConnected())
	{
		this->twitchViewerNameToSpawn = "Viewer_Name";

		return false;
	}

	wsServer->SendMessageToClient("{\"type\":\"request_viewer_name\"}");

	return true;
}

void ChaosMod::SavePlayerAttributes()
{
	Ped playerPed = PLAYER::PLAYER_PED_ID();
	Player player = PLAYER::PLAYER_ID();

	static Hash playerSkinArthur = GAMEPLAY::GET_HASH_KEY((char*)"Player_Zero");
	static Hash playerSkinJohn = GAMEPLAY::GET_HASH_KEY((char*)"Player_Three");
	
	Hash skin = ENTITY::GET_ENTITY_MODEL(playerPed);

	if (skin != playerSkinArthur && skin != playerSkinJohn)
	{
		return;
	}

	for (int i = 0; i < 3; i++)
	{
		playerAttributesRanks[i] = ATTRIBUTE::_0x147149F2E909323C(playerPed, i);
	}

	playerDeadEyeLevel = PLAYER::_0xCCE7C695C164C35F(player);


	playerOldClothes.clear();

	int32_t maxCategories = PED::_0xA622E66EEE92A08D(PLAYER::PLAYER_PED_ID());

	struct ComponentsStruct
	{
		alignas(32) uint8_t param1 = 0;
	};

	for (int32_t i = 0; i < maxCategories; i++)
	{
		ComponentsStruct st1;
		ComponentsStruct st2;
		Hash componentHash = PED::_0x77BA37622E22023B(PLAYER::PLAYER_PED_ID(), i, true, (Any*)&st1, (Any*)&st2);

		if (componentHash != 0)
		{
			playerOldClothes.insert(componentHash);
		}
	}
}

void ChaosMod::RestorePlayerAttributes()
{
	Ped playerPed = PLAYER::PLAYER_PED_ID();
	Player player = PLAYER::PLAYER_ID();

	for (int i = 0; i < 3; i++)
	{
		/** Reset attribute rank */
		ATTRIBUTE::_0x5DA12E025D47D4E5(playerPed, i, playerAttributesRanks[i]);

		/** Set core values */
		ATTRIBUTE::_0xC6258F41D86676E0(playerPed, i, 100);
	}

	ENTITY::SET_ENTITY_HEALTH(playerPed, ENTITY::GET_ENTITY_MAX_HEALTH(playerPed, 0), 0);

	PLAYER::RESTORE_PLAYER_STAMINA(player, 1.0f);
	PLAYER::RESTORE_SPECIAL_ABILITY(player, -1, 1);

	/** Special abilites */
	PLAYER::_0xAE637BB8EF017875(player, 0);
	PLAYER::_0x95EE1DEE1DCD9070(player, 1);
	PLAYER::_0x64FF4BF9AF59E139(player, 0);
	PLAYER::_0xA63FCAD3A6FEC6D2(player, 1);

	/** _SET_DEADEYE_ABILITY_LEVEL */
	PLAYER::_0xF0FE8E790BFEB5BB(player, playerDeadEyeLevel);

	while (!PED::_0xA0BC8FAED8CFEB3C(playerPed))
	{
		WAIT(100);
	}

	for (auto hash : playerOldClothes)
	{
		PED::_0xD3A7B003ED343FD9(playerPed, hash, 1, 0, 1);
	}

}