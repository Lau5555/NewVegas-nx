//! b280: ZR (disparar) llega al juego como está en el mando, sin los 80 ms que se le sumaban al
//! soltarlo. Con ellos, soltar y volver a apretar rápido se publicaba como un solo toque largo y
//! una semiautomática tiraba una vez. `NVSW_ZR_ESTIRADO=1` vuelve a lo de antes. Los demás botones
//! no pasan por acá. Un toque más corto que un cuadro no se pierde: lo guarda [`consulta`].
use std::sync::atomic::{AtomicU32, Ordering};

/// Lo que se estiraba (`HOLD_KEY_MS`).
const ESTIRADO_MS: f64 = 80.0;
/// Cada cuánto se deja la cuenta, y sólo si cambió.
const AVISO_MS: f64 = 10_000.0;

/// Los toques que vio el juego al preguntar por el mando.
static LEIDOS: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
pub(crate) struct Gatillo {
    estirar: bool,
    saldo: f64,
    /// La lectura anterior: la del mando y la que se habría publicado con el estirado.
    crudo: bool,
    largo: bool,
    /// Los toques del mando y cuántos de ellos se unen al anterior con el estirado.
    toques: u32,
    unidos: u32,
    /// Los toques y los leídos de la última cuenta dejada.
    avisados: (u32, u32),
    desde_aviso: f64,
}

impl Gatillo {
    pub fn nuevo(estirar: bool) -> Self {
        Self {
            estirar,
            ..Self::default()
        }
    }

    pub fn entorno() -> Self {
        Self::nuevo(std::env::var("NVSW_ZR_ESTIRADO").as_deref() == Ok("1"))
    }

    /// Una lectura del mando, `ms` después de la anterior: lo que se publica. La cuenta es la misma
    /// en los dos modos.
    pub fn paso(&mut self, abajo: bool, ms: f64) -> bool {
        let largo = if abajo {
            self.saldo = ESTIRADO_MS;
            true
        } else if self.saldo > 0.0 {
            self.saldo = (self.saldo - ms).max(0.0);
            true
        } else {
            false
        };
        if abajo && !self.crudo {
            self.toques = self.toques.wrapping_add(1);
            self.unidos = self.unidos.wrapping_add(u32::from(self.largo));
        }
        (self.crudo, self.largo) = (abajo, largo);
        self.desde_aviso += ms;
        if self.estirar { largo } else { abajo }
    }

    /// Todo suelto, sin perder la cuenta (panel, HOME).
    pub fn soltar(&mut self) {
        (self.saldo, self.crudo, self.largo) = (0.0, false, false);
    }

    /// La cuenta acumulada desde el arranque. `leidos` puede ir un toque atrás hasta la próxima
    /// consulta: cuando se pone al día, sale otra cuenta.
    pub fn aviso(&mut self) -> Option<String> {
        self.aviso_con(LEIDOS.load(Ordering::Relaxed))
    }

    fn aviso_con(&mut self, leidos: u32) -> Option<String> {
        if self.desde_aviso < AVISO_MS {
            return None;
        }
        self.desde_aviso = 0.0;
        if (self.toques, leidos) == self.avisados {
            return None;
        }
        self.avisados = (self.toques, leidos);
        Some(format!(
            "[zr280] estirado {}, acumulado: toques {}, leidos {}, unidos con 80 ms {}",
            u8::from(self.estirar),
            self.toques,
            leidos,
            self.unidos
        ))
    }
}

/// El juego vio bajar ZR.
pub(crate) fn leido() {
    LEIDOS.fetch_add(1, Ordering::Relaxed);
}

/// Bloque 169: lo que ve una consulta del juego y lo que queda apretado para la siguiente. Lo que
/// la anterior vio apretado y se soltó desde entonces se ve suelto ahora; si además se volvió a
/// apretar (sigue apretado o hubo una pulsación), apretado en la próxima.
pub(crate) fn consulta(ahora: u32, pulsados: u32, soltados: u32, visto: u32) -> (u32, u32) {
    let suelto = visto & soltados;
    ((ahora | pulsados) & !suelto, suelto & (ahora | pulsados))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El camino completo: mando cada `hid` ms, [`Gatillo`], marcas del bloque 169 y [`consulta`]
    /// cada `cuadro` ms. Devuelve las veces que el juego vio bajar ZR, si terminó arriba y el
    /// estado del gatillo.
    fn jugar(
        estirar: bool,
        toques: &[(f64, f64)],
        hid: f64,
        cuadro: f64,
        fase: f64,
    ) -> (u32, bool, Gatillo) {
        let mut g = Gatillo::nuevo(estirar);
        let fin = toques.last().unwrap().1 + 500.0;
        let (mut antes, mut pulsados, mut soltados, mut visto, mut bajadas) =
            (0u32, 0u32, 0u32, 0u32, 0);
        let (mut t_hid, mut t_juego) = (0.0, fase);
        while t_hid < fin || t_juego < fin {
            if t_hid <= t_juego {
                let abajo = toques.iter().any(|&(a, b)| a <= t_hid && t_hid < b);
                let ahora = u32::from(g.paso(abajo, hid));
                pulsados |= ahora & !antes;
                soltados |= antes & !ahora;
                antes = ahora;
                t_hid += hid;
            } else {
                let (ver, queda) = consulta(antes, pulsados, soltados, visto);
                (pulsados, soltados) = (queda, 0);
                bajadas += ver & !visto;
                visto = ver;
                t_juego += cuadro;
            }
        }
        (bajadas, visto == 0, g)
    }

    fn serie(n: usize, dura: f64, cada: f64) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| 200.0 + i as f64 * cada)
            .map(|a| (a, a + dura))
            .collect()
    }

    #[test]
    fn estirado_es_igual_a_la_b279() {
        let (mut g, mut hold, mut azar) = (Gatillo::nuevo(true), 0.0f64, 7u32);
        for _ in 0..200_000 {
            azar = azar.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let (abajo, ms) = ((azar >> 24) < 40, 5.0 + f64::from((azar >> 16) & 15));
            let mut viejo = abajo;
            if abajo {
                hold = 80.0;
            } else if hold > 0.0 {
                hold = (hold - ms).max(0.0);
                viejo = true;
            }
            assert_eq!(g.paso(abajo, ms), viejo);
        }
    }

    #[test]
    fn los_toques_rapidos_llegan_todos() {
        for hid in [10.0, 10.25] {
            for fase in 0..50 {
                let toques = serie(20, 90.0, 160.0);
                let (antes, _, _) = jugar(true, &toques, hid, 50.0, f64::from(fase));
                let (ahora, arriba, g) = jugar(false, &toques, hid, 50.0, f64::from(fase));
                assert!(antes <= 2, "{antes}");
                assert_eq!((ahora, arriba, g.toques), (20, true, 20));
                assert!(g.unidos >= 18, "{}", g.unidos);
            }
        }
    }

    #[test]
    fn un_toque_da_una_bajada_y_termina_arriba() {
        for estirar in [false, true] {
            for dura in [11.0, 20.0, 30.0, 60.0, 90.0, 3000.0] {
                for cuadro in [33.3, 50.0, 66.7, 131.0] {
                    for fase in 0..66 {
                        let r = jugar(estirar, &serie(1, dura, 1.0), 10.0, cuadro, f64::from(fase));
                        assert_eq!((r.0, r.1), (1, true), "{estirar} {dura} {cuadro} {fase}");
                    }
                }
            }
        }
    }

    /// El juego distingue un toque nuevo sólo si una consulta lo vio suelto: con toques más seguidos
    /// que dos cuadros se pierde alguno en los dos modos, y por debajo de 15 FPS el orden entre ellos
    /// depende de la fase. Con dos cuadros por toque llegan todos.
    #[test]
    fn nunca_sobran_bajadas_y_en_total_llegan_mas() {
        for cuadro in [33.3, 50.0, 66.7, 131.0] {
            let (mut nuevos, mut viejos) = (0, 0);
            for cada in (30..300).step_by(7).map(f64::from) {
                for fase in 0..20 {
                    let toques = serie(20, cada * 0.5, cada);
                    let (nuevo, arriba, g) = jugar(false, &toques, 10.25, cuadro, f64::from(fase));
                    let (viejo, _, _) = jugar(true, &toques, 10.25, cuadro, f64::from(fase));
                    assert!(arriba && nuevo <= g.toques && g.toques <= 20);
                    assert!(
                        cuadro > 50.0 || nuevo >= viejo,
                        "{cada} {cuadro} {fase}: {nuevo} {viejo}"
                    );
                    assert!(
                        cada < 2.0 * cuadro + 12.0 || nuevo == 20,
                        "{cada} {cuadro} {fase}: {nuevo}"
                    );
                    (nuevos, viejos) = (nuevos + nuevo, viejos + viejo);
                }
            }
            assert!(nuevos > viejos, "{cuadro}: {nuevos} {viejos}");
        }
    }

    #[test]
    fn soltar_corta_el_estirado_y_la_cuenta_sale_una_vez() {
        let mut g = Gatillo::nuevo(true);
        assert!(g.paso(true, 10.0) && g.paso(false, 10.0));
        g.soltar();
        assert!(!g.paso(false, 10.0) && g.aviso_con(1).is_none());
        g.paso(false, AVISO_MS);
        let linea = g.aviso_con(1).unwrap();
        assert!(
            linea.ends_with("toques 1, leidos 1, unidos con 80 ms 0"),
            "{linea}"
        );
        g.paso(false, AVISO_MS);
        assert!(g.aviso_con(1).is_none());
    }

    /// Un único toque justo cuando toca dejar la cuenta, y después silencio: la primera sale antes
    /// de que el juego lo lea y la siguiente la corrige, una sola vez.
    #[test]
    fn un_toque_al_borde_del_aviso_se_corrige_despues() {
        let mut g = Gatillo::nuevo(false);
        g.paso(true, AVISO_MS);
        assert!(g.aviso_con(0).unwrap().contains("toques 1, leidos 0,"));
        g.paso(false, 10.0);
        assert!(g.aviso_con(1).is_none());
        g.paso(false, AVISO_MS);
        assert!(g.aviso_con(1).unwrap().contains("toques 1, leidos 1,"));
        g.paso(false, AVISO_MS);
        assert!(g.aviso_con(1).is_none());
    }
}
