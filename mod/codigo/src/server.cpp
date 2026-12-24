#include "server.h"
#include "origin.h"
#include "script.h"
#include <main.h>
#include <algorithm>

WebSocketServer::WebSocketServer()
{

}

void WebSocketServer::Init(int32_t port)
{
	/** Runs before the open handler: a rejected page never replaces the app */
	instance.set_validate_handler([this](websocketpp::connection_hdl hdl) {
		bool bAllowed = IsAllowedClient(instance, hdl);
		if (!bAllowed && !bRejectionLogged)
		{
			bRejectionLogged = true;
			ChaosMod::LogToFile("Rejected a WebSocket connection from a web page (Origin header)");
		}
		return bAllowed;
	});
	instance.set_open_handler(bind(&WebSocketServer::OnConnect, this, std::placeholders::_1));
	instance.set_close_handler(bind(&WebSocketServer::OnDisconnect, this, std::placeholders::_1));
	instance.set_message_handler(bind(&WebSocketServer::OnMessage, this, std::placeholders::_1, std::placeholders::_2));

	instance.set_access_channels(websocketpp::log::alevel::none);
	instance.set_error_channels(websocketpp::log::elevel::none);

	instance.init_asio();
	instance.set_reuse_addr(true);

	try
	{
		instance.listen("127.0.0.1", std::to_string(port));
		instance.start_accept();
	}
	catch (...)
	{
		std::string logStr = "Could not listen on port " + std::to_string(port);
		ChaosMod::LogToFile(logStr.c_str());
	}
}

void WebSocketServer::Run()
{
	ChaosMod::LogToFile("Started WebSockets thread & server");

	bStarted = true;
	bool bJoinThread = false;
	while (true)
	{
		ChaosMod::globalMutex.lock();

		uint32_t lastTick = ChaosMod::LastTick;

		if (GetTickCount() > lastTick + 5000)
		{
			bool bGamePaused = UI::IS_PAUSE_MENU_ACTIVE();
			Ped ped = PLAYER::PLAYER_PED_ID();

			/** If game thread is sleeping, but game is not paused by player */
			bool bReloading = !bGamePaused;

			if (bReloading)
			{
				if (ChaosMod::PLAYER_PED)
				{
					bReloading = ChaosMod::PLAYER_PED != ped;
				}
				else
				{
					bReloading = false;
				}
			}

			if (bReloading)
			{
				Stop();
				bJoinThread = true;
				bStarted = false;
			}

			ChaosMod::LastTick = GetTickCount();
		}

		ChaosMod::globalMutex.unlock();

		if (!bStarted) break;

		FlushOutgoing();

		/** Nothing to do: don't spin a whole CPU core */
		if (instance.poll_one() == 0)
		{
			Sleep(1);
		}

		if (!bStarted) break;
	}

	if (bJoinThread && ChaosMod::Singleton)
	{
		ChaosMod::LogToFile("Stopping WebSockets server (game loading)");

		ChaosMod::globalMutex.lock();
		delete ChaosMod::Singleton->wsServer;
		ChaosMod::Singleton->wsServer = nullptr;
		ChaosMod::globalMutex.unlock();
	}
}

void WebSocketServer::FlushOutgoing()
{
	std::vector<std::string> messages;

	outMutex.lock();
	messages.swap(outQueue);
	outMutex.unlock();

	if (!this->client)
	{
		return;
	}

	for (auto& msg : messages)
	{
		try
		{
			instance.send(*this->client, msg, websocketpp::frame::opcode::value::text);
		}
		catch (...)
		{
			ChaosMod::LogToFile("Failed to send a message to the client");
		}
	}
}

static std::string GetStringMember(rapidjson::Value& obj, const char* key)
{
	if (obj.IsObject() && obj.HasMember(key) && obj[key].IsString())
	{
		return obj[key].GetString();
	}

	return "";
}

/** "~" starts game format codes and "<" HTML tags: names from the app are plain text */
static std::string SanitizeText(std::string text)
{
	text.erase(std::remove_if(text.begin(), text.end(), [](char c) { return c == '~' || c == '<' || c == '>'; }), text.end());
	return text;
}

static int64_t GetIntMember(rapidjson::Value& obj, const char* key, int64_t fallback = 0)
{
	if (obj.IsObject() && obj.HasMember(key) && obj[key].IsNumber())
	{
		return obj[key].IsDouble() ? (int64_t)obj[key].GetDouble() : obj[key].GetInt64();
	}

	return fallback;
}

void WebSocketServer::OnMessage(websocketpp::connection_hdl hdl, _server::message_ptr msg)
{
	rapidjson::Document document;

	document.Parse(msg->get_payload().data());

	if (document.HasParseError() || !document.IsObject())
	{
		return;
	}

	std::string eventType = GetStringMember(document, "type");

	rapidjson::Value emptyObject(rapidjson::kObjectType);
	rapidjson::Value& data = (document.HasMember("data") && document["data"].IsObject()) ? document["data"] : emptyObject;

	if (eventType == "time")
	{
		OnAppTime(data);
	}
	else if (eventType == "votes")
	{
		OnAppVotes(data);
	}
	else if (eventType == "effect")
	{
		OnAppEffect(data);
	}
	else if (eventType == "viewer_name")
	{
		OnViewerName(GetStringMember(data, "name"));
	}
	else if (eventType == "idle")
	{
		ChaosMod::globalMutex.lock();
		ChaosMod::Singleton->appTime.bVisible = false;
		ChaosMod::Singleton->appVotes.bVisible = false;
		ChaosMod::globalMutex.unlock();
	}
	/** Old protocol (ChaosModRDRTwitch.exe) */
	else if (eventType == "spawn-twitch-viewer")
	{
		OnViewerName(GetStringMember(document, "name"));
	}
}

void WebSocketServer::OnAppTime(rapidjson::Value& data)
{
	ChaosMod::globalMutex.lock();

	auto& time = ChaosMod::Singleton->appTime;
	time.remaining = (int32_t)GetIntMember(data, "remaining");
	time.cooldown = (int32_t)GetIntMember(data, "cooldown", 1);
	if (time.cooldown < 1) time.cooldown = 1;
	time.mode = GetStringMember(data, "mode");
	time.bRapidFire = data.HasMember("rapidFire") && data["rapidFire"].IsBool() && data["rapidFire"].GetBool();
	time.receivedAt = GetTickCount();
	time.bVisible = true;

	ChaosMod::globalMutex.unlock();
}

void WebSocketServer::OnAppVotes(rapidjson::Value& data)
{
	std::vector<std::string> names;
	std::vector<int32_t> votes;

	if (data.HasMember("effects") && data["effects"].IsArray())
	{
		for (auto& name : data["effects"].GetArray())
		{
			names.push_back(name.IsString() ? SanitizeText(name.GetString()) : "");
		}
	}

	if (data.HasMember("votes") && data["votes"].IsArray())
	{
		for (auto& vote : data["votes"].GetArray())
		{
			votes.push_back(vote.IsInt() ? vote.GetInt() : 0);
		}
	}

	ChaosMod::globalMutex.lock();

	auto& state = ChaosMod::Singleton->appVotes;
	state.names = names;
	state.votes = votes;
	state.picked = (int32_t)GetIntMember(data, "pickedChoice", -1);
	state.bVisible = true;

	ChaosMod::globalMutex.unlock();
}

void WebSocketServer::OnAppEffect(rapidjson::Value& data)
{
	AppEffectRequest request;
	request.id = GetStringMember(data, "effectID");
	request.displayName = SanitizeText(GetStringMember(data, "displayName"));
	request.subtext = SanitizeText(GetStringMember(data, "subtext"));
	request.durationMs = (uint32_t)GetIntMember(data, "duration", 0);

	if (request.id.empty() && request.displayName.empty())
	{
		return;
	}

	ChaosMod::globalMutex.lock();
	ChaosMod::Singleton->appEffectQueue.push_back(request);
	ChaosMod::globalMutex.unlock();
}

void WebSocketServer::OnViewerName(const std::string& name)
{
	if (name.empty())
	{
		return;
	}

	ChaosMod::globalMutex.lock();

	ChaosMod::Singleton->twitchViewerNameToSpawn = name;

	ChaosMod::globalMutex.unlock();
}

void WebSocketServer::OnConnect(websocketpp::connection_hdl hdl)
{
	ChaosMod::LogToFile("Websockets client connected");

	if (this->client)
	{
		/** Only one client: the newest connection wins */
		try
		{
			instance.close(*this->client, websocketpp::close::status::going_away, "Replaced");
		}
		catch (...)
		{
		}

		delete this->client;
	}

	this->client = new websocketpp::connection_hdl(hdl);
	bHasClient = true;

	ChaosMod::globalMutex.lock();
	ChaosMod::Singleton->bAppHelloPending = true;
	ChaosMod::globalMutex.unlock();
}

void WebSocketServer::OnDisconnect(websocketpp::connection_hdl hdl)
{
	if (!this->client || this->client->lock() != hdl.lock())
	{
		/** An old (replaced) connection closed */
		return;
	}

	ChaosMod::LogToFile("Websockets client disconnected");

	/** No globalMutex here: Stop() can run while the game thread holds it. DrawUI checks HasClient() */
	delete this->client;
	this->client = nullptr;
	bHasClient = false;
}

void WebSocketServer::SendMessageToClient(std::string msg)
{
	outMutex.lock();
	outQueue.push_back(msg);
	outMutex.unlock();
}

void WebSocketServer::SendMessageToClient(const char* msg)
{
	SendMessageToClient(std::string(msg));
}

void WebSocketServer::Stop()
{
	bStarted = false;

	try
	{
		instance.stop_listening();
	}
	catch (...)
	{
	}

	instance.stop_perpetual();
	instance.stop();

	if (this->client)
	{
		delete this->client;
		this->client = nullptr;
	}

	bHasClient = false;
}
