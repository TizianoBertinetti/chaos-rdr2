#pragma once

#include "pch.h"
#include <atomic>
#include <mutex>
#include <thread>
#include <vector>

/**
 * WebSocket server that Streamer Hub connects to (ws://127.0.0.1:<port>).
 * Protocol: see PROTOCOL.md. Messages are queued and sent from the server thread.
 *
 * The server thread never calls game functions: it only fills the ChaosMod queues under globalMutex.
 * Only that thread touches the socket and `client`; Start() and Stop() belong to the game thread.
 */
class WebSocketServer
{
public:
	typedef websocketpp::server <websocketpp::config::asio> _server;

	~WebSocketServer() { Stop(); }

	/** Opens the port and starts the server thread. False if the port can't be opened */
	bool Start(uint16_t port);

	/** Closes everything and waits for the thread. Never call it with globalMutex locked */
	void Stop();

	/** For DllMain: the thread can't be joined there, so it only waits a moment for it */
	void StopFromDllMain();

	uint16_t GetPort() const { return port; }
	bool IsListening() const { return thread.joinable(); }

	void OnMessage(websocketpp::connection_hdl hdl, _server::message_ptr msg);
	void OnConnect(websocketpp::connection_hdl hdl);
	void OnDisconnect(websocketpp::connection_hdl hdl);

	/** Thread-safe: the message is sent from the server thread */
	void SendMessageToClient(std::string msg);
	void SendMessageToClient(const char* msg);

	bool HasClient() const { return bHasClient; }

private:
	void Run();

	std::thread thread;
	uint16_t port = 0;

	_server instance;
	websocketpp::connection_hdl* client = nullptr;
	/** A page can retry forever: log only the first one */
	bool bRejectionLogged = false;

	std::mutex outMutex;
	std::vector<std::string> outQueue;

	void FlushOutgoing();

	void OnAppTime(rapidjson::Value& data);
	void OnAppVotes(rapidjson::Value& data);
	void OnAppEffect(rapidjson::Value& data);
	void OnViewerName(const std::string& name);

	std::atomic<bool> bStarted = std::atomic<bool>(false);
	std::atomic<bool> bFinished = std::atomic<bool>(false);
	std::atomic<bool> bHasClient = std::atomic<bool>(false);
};
