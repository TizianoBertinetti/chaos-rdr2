// Test of src/origin.h against a real websocketpp server. Run: tools\test_origin.cmd
#include <websocketpp/config/asio_no_tls.hpp>
#include <websocketpp/server.hpp>
#include <cstdio>
#include <string>
#include <thread>

#include "../src/origin.h"

typedef websocketpp::server<websocketpp::config::asio> Server;

static std::string Handshake(uint16_t port, const std::string& extraHeader)
{
	asio::io_context context;
	asio::ip::tcp::socket socket(context);
	socket.connect(asio::ip::tcp::endpoint(asio::ip::make_address("127.0.0.1"), port));

	std::string request = "GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
		"Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n" + extraHeader + "\r\n";
	asio::write(socket, asio::buffer(request));

	asio::streambuf response;
	asio::read_until(socket, response, "\r\n");
	std::istream stream(&response);
	std::string status;
	std::getline(stream, status);
	return status;
}

int main()
{
	Server server;
	int opened = 0;

	server.set_access_channels(websocketpp::log::alevel::none);
	server.set_error_channels(websocketpp::log::elevel::none);
	server.init_asio();
	server.set_validate_handler([&server](websocketpp::connection_hdl hdl) { return IsAllowedClient(server, hdl); });
	server.set_open_handler([&opened](websocketpp::connection_hdl) { opened++; });
	server.listen(asio::ip::tcp::endpoint(asio::ip::make_address("127.0.0.1"), 0));
	server.start_accept();

	asio::error_code error;
	uint16_t port = server.get_local_endpoint(error).port();
	std::thread thread([&server]() { server.run(); });

	struct Case { const char* name; const char* header; const char* status; };
	const Case cases[] = {
		{ "desktop app (no Origin)", "", "101" },
		{ "web page", "Origin: https://example.com\r\n", "403" },
		{ "localhost page", "Origin: http://localhost:3000\r\n", "403" },
		{ "file or sandboxed page", "Origin: null\r\n", "403" },
		{ "lowercase header", "origin: https://example.com\r\n", "403" },
	};

	int failed = 0;
	for (const Case& test : cases)
	{
		std::string status = Handshake(port, test.header);
		bool ok = status.find(test.status) != std::string::npos;
		failed += ok ? 0 : 1;
		std::printf("%s %s: %s\n", ok ? "ok  " : "FAIL", test.name, status.c_str());
	}

	std::this_thread::sleep_for(std::chrono::milliseconds(200));
	server.stop();
	thread.join();

	if (opened != 1)
	{
		std::printf("FAIL open handler ran %d times, expected 1\n", opened);
		failed++;
	}

	std::printf("%d failed\n", failed);
	return failed ? 1 : 0;
}
