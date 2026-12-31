//! Traer una dirección por HTTPS con curl, revisando el certificado del servidor.

use crate::Falla;

/// Baja `url` y le pasa cada trozo a `recibir`, que devuelve `false` para cortar. `seguir` se
/// consulta también cuando no llega nada.
#[cfg(not(con_curl))]
pub fn traer(
    _url: &str,
    _recibir: &mut dyn FnMut(&[u8]) -> bool,
    _seguir: &dyn Fn() -> bool,
) -> Result<(), Falla> {
    Err(Falla::SinRed)
}

#[cfg(con_curl)]
pub use con_curl::traer;

#[cfg(con_curl)]
mod con_curl {
    use super::Falla;
    use std::ffi::{c_char, c_int, c_long, c_void, CString};

    // De `curl/curl.h`. Son parte de la ABI de curl: no cambian entre versiones.
    const GLOBAL_TODO: c_long = 3;
    const WRITEDATA: c_int = 10001;
    const URL: c_int = 10002;
    const USERAGENT: c_int = 10018;
    const XFERINFODATA: c_int = 10057;
    const LOW_SPEED_LIMIT: c_int = 19;
    const LOW_SPEED_TIME: c_int = 20;
    const NOPROGRESS: c_int = 43;
    const FAILONERROR: c_int = 45;
    const FOLLOWLOCATION: c_int = 52;
    const SSL_VERIFYPEER: c_int = 64;
    const MAXREDIRS: c_int = 68;
    const CONNECTTIMEOUT: c_int = 78;
    const SSL_VERIFYHOST: c_int = 81;
    const BUFFERSIZE: c_int = 98;
    const NOSIGNAL: c_int = 99;
    const PROTOCOLS: c_int = 181;
    const REDIR_PROTOCOLS: c_int = 182;
    const WRITEFUNCTION: c_int = 20011;
    const XFERINFOFUNCTION: c_int = 20219;
    const SOLO_HTTPS: c_long = 2;
    const RESPONSE_CODE: c_int = 0x20_0002;
    const E_HTTP: c_int = 22;

    unsafe extern "C" {
        fn curl_global_init(que: c_long) -> c_int;
        fn curl_global_cleanup();
        fn curl_easy_init() -> *mut c_void;
        fn curl_easy_setopt(curl: *mut c_void, opcion: c_int, ...) -> c_int;
        fn curl_easy_perform(curl: *mut c_void) -> c_int;
        fn curl_easy_getinfo(curl: *mut c_void, que: c_int, ...) -> c_int;
        fn curl_easy_cleanup(curl: *mut c_void);
    }

    #[cfg(target_os = "horizon")]
    unsafe extern "C" {
        /// Con nulo, la configuración de siempre de libnx.
        fn socketInitialize(config: *const c_void) -> u32;
        fn socketExit();
    }

    /// Los sockets de la consola y curl, prendidos sólo mientras se usan.
    struct Red;

    impl Red {
        fn prender() -> Result<Red, Falla> {
            #[cfg(target_os = "horizon")]
            {
                let r = unsafe { socketInitialize(std::ptr::null()) };
                if r != 0 {
                    eprintln!("actualizador: socketInitialize {r:#x}");
                    return Err(Falla::SinRed);
                }
            }
            let r = unsafe { curl_global_init(GLOBAL_TODO) };
            if r != 0 {
                eprintln!("actualizador: curl_global_init {r}");
                #[cfg(target_os = "horizon")]
                unsafe {
                    socketExit()
                };
                return Err(Falla::SinRed);
            }
            Ok(Red)
        }
    }

    impl Drop for Red {
        fn drop(&mut self) {
            unsafe {
                curl_global_cleanup();
                #[cfg(target_os = "horizon")]
                socketExit();
            }
        }
    }

    struct Pedido<'a> {
        recibir: &'a mut dyn FnMut(&[u8]) -> bool,
        seguir: &'a dyn Fn() -> bool,
    }

    unsafe extern "C" fn llega(datos: *const u8, uno: usize, n: usize, p: *mut c_void) -> usize {
        let bytes = uno * n;
        if bytes == 0 {
            return 0;
        }
        // SAFETY: curl da `bytes` válidos y el `Pedido` que se le pasó, vivo durante `perform`.
        let (p, datos) =
            unsafe { (&mut *p.cast::<Pedido>(), std::slice::from_raw_parts(datos, bytes)) };
        // Un valor distinto de lo recibido corta la descarga.
        if (p.recibir)(datos) { bytes } else { 0 }
    }

    unsafe extern "C" fn avance(p: *mut c_void, _: i64, _: i64, _: i64, _: i64) -> c_int {
        // SAFETY: como en `llega`.
        let p = unsafe { &*p.cast::<Pedido>() };
        c_int::from(!(p.seguir)())
    }

    pub fn traer(
        url: &str,
        recibir: &mut dyn FnMut(&[u8]) -> bool,
        seguir: &dyn Fn() -> bool,
    ) -> Result<(), Falla> {
        let url = CString::new(url).map_err(|_| Falla::GitHub(0))?;
        let _red = Red::prender()?;
        let mut pedido = Pedido { recibir, seguir };
        let p: *mut c_void = (&raw mut pedido).cast();
        // SAFETY: cada opción lleva el tipo que curl espera (`long`, puntero o función), y `url`
        // y `pedido` viven hasta después de `cleanup`.
        let (r, codigo) = unsafe {
            let c = curl_easy_init();
            if c.is_null() {
                return Err(Falla::SinRed);
            }
            let mut mal = 0;
            for (opcion, valor) in [
                (NOSIGNAL, 1),
                (FAILONERROR, 1),
                (FOLLOWLOCATION, 1),
                (MAXREDIRS, 5),
                (PROTOCOLS, SOLO_HTTPS),
                (REDIR_PROTOCOLS, SOLO_HTTPS),
                (SSL_VERIFYPEER, 1),
                (SSL_VERIFYHOST, 2),
                (CONNECTTIMEOUT, 20),
                (LOW_SPEED_LIMIT, 512),
                (LOW_SPEED_TIME, 30),
                (NOPROGRESS, 0),
            ] {
                let valor: c_long = valor;
                mal |= curl_easy_setopt(c, opcion, valor);
            }
            // Sólo velocidad: si no la acepta, sigue con la suya.
            curl_easy_setopt(c, BUFFERSIZE, 128 * 1024 as c_long);
            let agente: *const c_char = c"nvswitch-updater".as_ptr();
            mal |= curl_easy_setopt(c, USERAGENT, agente);
            mal |= curl_easy_setopt(c, URL, url.as_ptr());
            let f: unsafe extern "C" fn(*const u8, usize, usize, *mut c_void) -> usize = llega;
            mal |= curl_easy_setopt(c, WRITEFUNCTION, f);
            mal |= curl_easy_setopt(c, WRITEDATA, p);
            let f: unsafe extern "C" fn(*mut c_void, i64, i64, i64, i64) -> c_int = avance;
            mal |= curl_easy_setopt(c, XFERINFOFUNCTION, f);
            mal |= curl_easy_setopt(c, XFERINFODATA, p);
            let r = if mal == 0 { curl_easy_perform(c) } else { -1 };
            let mut codigo: c_long = 0;
            curl_easy_getinfo(c, RESPONSE_CODE, &raw mut codigo);
            curl_easy_cleanup(c);
            (r, codigo)
        };
        match r {
            0 => Ok(()),
            E_HTTP => {
                eprintln!("actualizador: el servidor respondió {codigo}");
                Err(Falla::GitHub(codigo as u32))
            }
            _ => {
                eprintln!("actualizador: curl {r}");
                Err(Falla::SinRed)
            }
        }
    }
}
