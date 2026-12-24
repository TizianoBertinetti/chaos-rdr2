#pragma once

#include <websocketpp/common/connection_hdl.hpp>
#include <websocketpp/http/constants.hpp>

/**
 * Browsers always send "Origin" in a WebSocket handshake; Streamer Hub and ChaosRDR2 never do.
 * A request with that header is a web page trying to control the game: reject it (403).
 */
template <typename Server>
bool IsAllowedClient(Server& server, websocketpp::connection_hdl hdl)
{
	auto connection = server.get_con_from_hdl(hdl);
	if (connection->get_request_header("Origin").empty())
	{
		return true;
	}

	connection->set_status(websocketpp::http::status_code::forbidden);
	return false;
}
