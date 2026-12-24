#pragma once

#include "pch.h"
#include <atomic>
#include <mutex>
#include <vector>

/**
 * WebSocket server that Streamer Hub connects to (ws://127.0.0.1:<port>).
 * Protocol: see PROTOCOL.md. Messages are queued and sent from the server thread.
 */
class WebSocketServer
{
public:
	typedef websocketpp::server <websocketpp::config::asio> _server;

	WebSocketServer();

	void Init(int32_t port = 9149);
	void Run();

	void OnMessage(websocketpp::connection_hdl hdl, _server::message_ptr msg);
	void OnConnect(websocketpp::connection_hdl hdl);
	void OnDisconnect(websocketpp::connection_hdl hdl);

	/** Thread-safe: the message is sent from the server thread */
	void SendMessageToClient(std::string msg);
	void SendMessageToClient(const char* msg);

	bool HasClient() const { return bHasClient; }

	void Stop();

private:
	_server instance;
	websocketpp::connection_hdl* client = nullptr;
	/** A page can retry forever and every log line rewrites the whole file: log only the first one */
	bool bRejectionLogged = false;

	std::mutex outMutex;
	std::vector<std::string> outQueue;

	void FlushOutgoing();

	void OnAppTime(rapidjson::Value& data);
	void OnAppVotes(rapidjson::Value& data);
	void OnAppEffect(rapidjson::Value& data);
	void OnViewerName(const std::string& name);

	std::atomic<bool> bStarted = std::atomic<bool>(false);
	std::atomic<bool> bHasClient = std::atomic<bool>(false);
};
