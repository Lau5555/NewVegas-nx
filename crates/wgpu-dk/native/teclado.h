// El teclado de la consola (`swkbd`). Bloquea al que llama hasta que se cierra: con el teclado abierto no se puede
// presentar ni pedir una imagen de la pantalla. Lo comprueba y lo espera quien llama (`host/src/teclado.rs`).
//
// Sin unos 3,6 MiB libres en la memoria del sistema el teclado arranca igual y tumba la consola entera (cierre de `hid`,
// visto en renut_nx): se mira antes. Si la consola no deja leerla, se abre.
#pragma once

enum { teclado_aceptado, teclado_cancelado, teclado_sin_memoria, teclado_fallo };
#define TECLADO_MEMORIA 3800000ull

static uint64_t teclado_memoria_libre(void) {
    u64 total = 0, usada = 0;
    if (!envIsSyscallHinted(0x6F)
        || R_FAILED(svcGetSystemInfo(&total, SystemInfoType_TotalPhysicalMemorySize, INVALID_HANDLE, 2))
        || R_FAILED(svcGetSystemInfo(&usada, SystemInfoType_UsedPhysicalMemorySize, INVALID_HANDLE, 2)))
        return UINT64_MAX;
    return total > usada ? total - usada : 0;
}

// Textos en UTF-8 terminados en 0. `detalle`: los bytes libres sin memoria, o el error de la consola.
uint32_t dkp_teclado(const char *titulo, const char *inicial, uint32_t maximo, char *salida, uint32_t cabe,
                     uint64_t *detalle) {
    salida[0] = 0;
    *detalle = teclado_memoria_libre();
    if (*detalle < TECLADO_MEMORIA) return teclado_sin_memoria;
    SwkbdConfig teclado;
    Result rc = swkbdCreate(&teclado, 0);
    if (R_FAILED(rc)) {
        *detalle = rc;
        return teclado_fallo;
    }
    swkbdConfigMakePresetDefault(&teclado);
    swkbdConfigSetReturnButtonFlag(&teclado, 0);
    swkbdConfigSetStringLenMin(&teclado, 1);
    swkbdConfigSetStringLenMax(&teclado, maximo);
    swkbdConfigSetTextDrawType(&teclado, SwkbdTextDrawType_Line);
    swkbdConfigSetHeaderText(&teclado, titulo);
    swkbdConfigSetGuideText(&teclado, titulo);
    swkbdConfigSetInitialText(&teclado, inicial);
    rc = swkbdShow(&teclado, salida, cabe);
    swkbdClose(&teclado);
    *detalle = rc;
    if (R_SUCCEEDED(rc)) return teclado_aceptado;
    return rc == MAKERESULT(Module_Libnx, LibnxError_LibAppletBadExit) ? teclado_cancelado : teclado_fallo;
}
