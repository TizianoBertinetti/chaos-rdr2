#include <main.h>
#include "script.h"
#include <string>

BOOL APIENTRY DllMain(HMODULE hInstance, DWORD reason, LPVOID lpReserved)
{
	switch (reason)
	{
	case DLL_PROCESS_ATTACH:
		ChaosMod::hInstance = hInstance;
		scriptRegister(hInstance, ChaosMod::ScriptMain);
		keyboardHandlerRegister(ChaosMod::OnKeyboardMessage);
		break;
	case DLL_PROCESS_DETACH:

		/** lpReserved: the game is closing and Windows already ended the server thread */
		if (!lpReserved && ChaosMod::wsServer)
		{
			ChaosMod::wsServer->StopFromDllMain();
		}

		scriptUnregister(hInstance);
		keyboardHandlerUnregister(ChaosMod::OnKeyboardMessage);
		break;
	}
	return TRUE;
}
