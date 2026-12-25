// Test of src/server.cpp and src/Misc/config.cpp without the game. Run: tools\test_server.cmd
// ScriptHookRDR2.dll is delay-loaded and not present: any native call from here ends the test.
#include "../src/script.h"

#include <chrono>
#include <cstdio>
#include <fstream>

typedef asio::ip::tcp tcp;

ChaosMod* ChaosMod::Singleton = nullptr;
std::mutex ChaosMod::globalMutex;
HMODULE ChaosMod::hInstance = 0;
WebSocketServer* ChaosMod::wsServer = nullptr;
uint32_t ChaosMod::_DeltaTime = 0;
ChaosMod::ChaosMod() {}
ChaosMod::~ChaosMod() {}
ChaosMod* ChaosMod::Get() { return Singleton; }
void ChaosMod::LogToFile(const char*) {}

static int failed = 0;

static void Check(const char* name, bool ok)
{
	std::printf("%s %s\n", ok ? "ok  " : "FAIL", name);
	failed += ok ? 0 : 1;
}

template <typename F>
static bool WaitFor(F condition)
{
	for (int i = 0; i < 300; i++)
	{
		if (condition()) return true;
		std::this_thread::sleep_for(std::chrono::milliseconds(10));
	}
	return false;
}

/** Bare WebSocket client */
struct Client
{
	asio::io_context context;
	tcp::socket socket{ context };
	/** Bytes already read and not used yet */
	std::string pending;
	std::string response;

	bool Connect(uint16_t port, const std::string& extraHeaders = "")
	{
		asio::error_code error;
		socket.connect(tcp::endpoint(asio::ip::make_address("127.0.0.1"), port), error);
		if (error) return false;
		DWORD timeout = 3000;
		setsockopt(socket.native_handle(), SOL_SOCKET, SO_RCVTIMEO, (const char*)&timeout, sizeof(timeout));

		std::string request = "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
			"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n" + extraHeaders + "\r\n";
		asio::write(socket, asio::buffer(request), error);
		response.clear();
		size_t length = asio::read_until(socket, asio::dynamic_buffer(response), "\r\n\r\n", error);
		pending = response.substr(length);
		response.resize(length);
		return response.starts_with("HTTP/1.1 101");
	}

	bool Need(size_t bytes)
	{
		while (pending.size() < bytes)
		{
			char chunk[1024];
			asio::error_code error;
			size_t length = socket.read_some(asio::buffer(chunk), error);
			if (error) return false;
			pending.append(chunk, length);
		}
		return true;
	}

	/** Next frame from the server: its opcode (1 text, 8 close, -1 nothing) and its text */
	std::pair<int, std::string> Receive()
	{
		if (!Need(2)) return { -1, "" };
		int opcode = pending[0] & 0x0F;
		size_t length = pending[1] & 0x7F, header = 2;
		if (length == 126)
		{
			if (!Need(4)) return { -1, "" };
			length = (uint8_t(pending[2]) << 8) | uint8_t(pending[3]);
			header = 4;
		}
		if (!Need(header + length)) return { -1, "" };
		std::string text = pending.substr(header, length);
		pending.erase(0, header + length);
		return { opcode, text };
	}

	/** Text frame, up to 65535 bytes, with a zero mask */
	bool Send(const std::string& text)
	{
		std::string frame = "\x81";
		/** The shortest length encoding is the only valid one */
		if (text.size() < 126)
		{
			frame += char(0x80 | text.size());
		}
		else
		{
			frame += char(0x80 | 126);
			frame += char(text.size() >> 8);
			frame += char(text.size() & 0xFF);
		}
		frame += std::string(4, '\0') + text;
		asio::error_code error;
		asio::write(socket, asio::buffer(frame), error);
		return !error;
	}
};

template <typename F>
static auto Locked(F read)
{
	std::lock_guard<std::mutex> lock(ChaosMod::globalMutex);
	return read(*ChaosMod::Singleton);
}

static void TestServer()
{
	auto* server = new WebSocketServer();
	uint16_t port = 0;
	for (uint16_t candidate = 39149; candidate < 39199 && !port; candidate++)
	{
		if (server->Start(candidate)) port = candidate;
		else { delete server; server = new WebSocketServer(); }
	}
	Check("starts", port != 0);

	WebSocketServer second;
	Check("a busy port is reported", !second.Start(port) && !second.IsListening());

	{
		Client client;
		Check("the app connects", client.Connect(port) && WaitFor([&] { return server->HasClient(); }));
		Check("the mod has to say hello", WaitFor([] { return Locked([](ChaosMod& mod) { return mod.bAppHelloPending; }); }));

		const std::string text = R"({"type":"hello"})", large(300, 'x');
		server->SendMessageToClient(text);
		server->SendMessageToClient(large);
		bool first = client.Receive() == std::pair<int, std::string>(1, text);
		Check("the mod's messages reach the app, in order", first && client.Receive() == std::pair<int, std::string>(1, large));

		Client page;
		Check("a web page is rejected", !page.Connect(port, "Origin: https://example.com\r\n") && page.response.find(" 403 ") != std::string::npos);
		server->SendMessageToClient(text);
		Check("and the app stays connected", client.Receive().second == text);

		client.Send("not json");
		client.Send("[1]");
		client.Send(R"({"type":"votes","data":{"effects":["a~r~b",3],"votes":[2,"x"],"pickedChoice":"no"}})");
		client.Send(R"({"type":"viewer_name","data":{"name":"~n~<b>Ana"}})");
		client.Send(R"({"type":"effect","data":{"effectID":"x","duration":1500}})");
		Check("messages reach the queues", WaitFor([] { return Locked([](ChaosMod& mod) { return mod.appEffectQueue.size() == 1; }); }));
		Check("wrong types are ignored", Locked([](ChaosMod& mod) { return mod.appVotes.names == std::vector<std::string>{ "arb", "" } && mod.appVotes.votes == std::vector<int32_t>{ 2, 0 } && mod.appVotes.picked == -1; }));
		Check("names carry no game format codes", Locked([](ChaosMod& mod) { return mod.viewerNames == std::deque<std::string>{ "nbAna" }; }));

		/** The game loads a save: ScriptMain runs again with another instance and the server goes on */
		ChaosMod::globalMutex.lock();
		ChaosMod::Singleton = new ChaosMod();
		ChaosMod::globalMutex.unlock();
		client.Send(R"({"type":"time","data":{"remaining":7,"cooldown":9}})");
		Check("the connection survives loading a save", WaitFor([] { return Locked([](ChaosMod& mod) { return mod.appTime.remaining == 7; }); }));

		Client newer;
		Check("the newest client wins", newer.Connect(port) && newer.Send(R"({"type":"idle"})")
			&& WaitFor([] { return Locked([](ChaosMod& mod) { return !mod.appTime.bVisible; }); }) && client.Receive().first == 8);
		server->SendMessageToClient(text);
		Check("and gets the answers", newer.Receive() == std::pair<int, std::string>(1, text));
	}
	Check("notices that the app left", WaitFor([&] { return !server->HasClient(); }));

	bool restarted = true;
	for (int i = 0; i < 20 && restarted; i++)
	{
		Client client;
		restarted = client.Connect(port);
		std::atomic<bool> flood = true;
		std::thread sender([&] { while (flood && client.Send(R"({"type":"votes","data":{"effects":["a"],"votes":[1]}})")) {} });
		std::this_thread::sleep_for(std::chrono::milliseconds(5));
		delete server;
		flood = false;
		sender.join();
		server = new WebSocketServer();
		restarted = restarted && server->Start(port);
	}
	Check("stops under load and reopens the same port 20 times", restarted);
	delete server;
}

static void TestConfig()
{
	auto* effect = ChaosMod::Singleton->EffectsMap["d"] = new Effect();
	effect->name = "Old";
	auto* meta = ChaosMod::Singleton->MetaEffectsMap["m"] = new MetaEffect();
	auto path = Config::GetFilePath();
	std::filesystem::create_directories(path.parent_path());
	std::ofstream(path) << R"({"interval":"x","votingDuration":25,"metaInterval":-1,"port":70000,"app":1,"drawTimer":false,
		"controls":{"activate":"F7","testEffect":118},
		"effects":[{"id":5},{"id":"a"},{"id":"b","name":3,"enabled":"no","chance":"x","duration":null},7,{"id":"c","enabled":false,"chance":99,"duration":12},{"id":"d","name":"New","duration":33}],
		"meta":[{"id":"m","name":"Meta","enabled":false,"duration":44},{"id":4,"duration":"x"}]})";

	Config config;
	config.Read();
	Check("config: wrong types keep the defaults", config.port == 9149 && config.bServer && config.metaInterval == 900 && ChaosMod::Singleton->effectsInterval == 90);
	Check("config: the right values are read", config.votingTime == 25 && !config.bDrawTimer && config.controls.testEffect == 118 && config.controls.activateMod == VK_F7);
	Check("config: effects", config.effects.size() == 5 && config.effects[2].bEnabled && config.effects[2].chance == 1
		&& !config.effects[3].bEnabled && config.effects[3].chance == 10 && config.effects[3].duration == 12);
	Check("config: reaches the effects", effect->name == "New" && effect->EffectDuration == 33);
	Check("config: reaches the meta effects", meta->name == "Meta" && meta->EffectDuration == 44 && !meta->bEnabled);

	std::ofstream(path) << R"({"interval":0,"votingDuration":4000000000})";
	config.Read();
	Check("config: times stay in range", ChaosMod::Singleton->effectsInterval == 10 && ChaosMod::Singleton->effectsVoteTime == 3600);
}

int main()
{
	setvbuf(stdout, nullptr, _IONBF, 0);
	ChaosMod::Singleton = new ChaosMod();
	TestServer();
	TestConfig();
	std::printf("%d failed\n", failed);
	return failed ? 1 : 0;
}
